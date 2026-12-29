//! Deterministic bounded 4-mode software macro scheduler (`NoRepeat`, `RepeatWhileHolding`, `Toggle`, `Sequence`).

use std::collections::BTreeMap;

use domain::{MacroPlaybackMode, MacroStep, SoftwareMacro};

/// Hard cap on simultaneously running software macros.
pub const MAX_ACTIVE_MACROS: usize = 32;
/// Hard cap on events emitted during a single [`MacroScheduler::poll`] tick.
pub const MAX_EVENTS_PER_TICK: usize = 256;
/// Hard cap on repeat iterations for a single held/toggled macro run.
pub const MAX_REPEAT_ITERATIONS: usize = 10_000;

/// Timestamped output step produced by [`MacroScheduler::poll`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledMacroEvent {
    /// Macro identifier emitting this step.
    pub macro_id: String,
    /// Scheduled monotonic timestamp in milliseconds.
    pub at_ms: u64,
    /// Concrete step to execute.
    pub step: MacroStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SequenceStage {
    Press,
    WhileHeld,
    AwaitRelease,
    Release,
}

#[derive(Debug, Clone)]
enum PlaybackKind {
    NoRepeat {
        steps: Vec<MacroStep>,
    },
    RepeatWhileHolding {
        steps: Vec<MacroStep>,
        held: bool,
    },
    Toggle {
        steps: Vec<MacroStep>,
    },
    Sequence {
        press: Vec<MacroStep>,
        while_held: Vec<MacroStep>,
        release: Vec<MacroStep>,
        stage: SequenceStage,
        held: bool,
    },
}

#[derive(Debug, Clone)]
struct ActiveMacro {
    id: String,
    kind: PlaybackKind,
    repeat_delay_ms: u64,
    cursor: usize,
    next_at_ms: u64,
    iterations: usize,
    finished: bool,
}

impl ActiveMacro {
    fn current_steps(&self) -> &[MacroStep] {
        match &self.kind {
            PlaybackKind::NoRepeat { steps }
            | PlaybackKind::RepeatWhileHolding { steps, .. }
            | PlaybackKind::Toggle { steps } => steps,
            PlaybackKind::Sequence {
                press,
                while_held,
                release,
                stage,
                ..
            } => match stage {
                SequenceStage::Press => press,
                SequenceStage::WhileHeld => while_held,
                SequenceStage::AwaitRelease => &[],
                SequenceStage::Release => release,
            },
        }
    }

    fn advance_end_of_slice(&mut self) {
        match &mut self.kind {
            PlaybackKind::NoRepeat { .. } => {
                self.finished = true;
            }
            PlaybackKind::RepeatWhileHolding { held, steps } => {
                self.iterations += 1;
                if !*held || steps.is_empty() || self.iterations >= MAX_REPEAT_ITERATIONS {
                    self.finished = true;
                } else {
                    self.cursor = 0;
                    self.next_at_ms = self.next_at_ms.saturating_add(self.repeat_delay_ms);
                }
            }
            PlaybackKind::Toggle { steps } => {
                self.iterations += 1;
                if steps.is_empty() || self.iterations >= MAX_REPEAT_ITERATIONS {
                    self.finished = true;
                } else {
                    self.cursor = 0;
                    self.next_at_ms = self.next_at_ms.saturating_add(self.repeat_delay_ms);
                }
            }
            PlaybackKind::Sequence {
                while_held,
                release,
                stage,
                held,
                ..
            } => match stage {
                SequenceStage::Press => {
                    self.cursor = 0;
                    if *held && !while_held.is_empty() {
                        *stage = SequenceStage::WhileHeld;
                    } else if *held && !release.is_empty() {
                        *stage = SequenceStage::AwaitRelease;
                    } else if !*held && !release.is_empty() {
                        *stage = SequenceStage::Release;
                    } else {
                        self.finished = true;
                    }
                }
                SequenceStage::AwaitRelease => {}
                SequenceStage::WhileHeld => {
                    self.iterations += 1;
                    if !*held || self.iterations >= MAX_REPEAT_ITERATIONS {
                        self.cursor = 0;
                        if release.is_empty() {
                            self.finished = true;
                        } else {
                            *stage = SequenceStage::Release;
                        }
                    } else {
                        self.cursor = 0;
                        self.next_at_ms = self.next_at_ms.saturating_add(self.repeat_delay_ms);
                    }
                }
                SequenceStage::Release => {
                    self.finished = true;
                }
            },
        }
    }
}

/// Pure, bounded, deterministic scheduler for all 4 G HUB software macro modes.
#[derive(Debug, Default)]
pub struct MacroScheduler {
    active: BTreeMap<String, ActiveMacro>,
}

impl MacroScheduler {
    /// Creates an empty macro scheduler.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of currently scheduled macros.
    #[must_use]
    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    /// Cancels all running macros immediately (used on profile switches).
    pub fn cancel_all(&mut self) {
        self.active.clear();
    }

    /// Handles a trigger press for `mac` at `now_ms`.
    ///
    /// For `Toggle` macros, pressing while active cancels the loop immediately.
    /// Returns `false` if rejected because [`MAX_ACTIVE_MACROS`] is already reached.
    pub fn trigger_press(&mut self, mac: &SoftwareMacro, now_ms: u64) -> bool {
        if matches!(mac.playback_mode, MacroPlaybackMode::Toggle)
            && self.active.remove(&mac.id).is_some()
        {
            return true;
        }
        if !self.active.contains_key(&mac.id) && self.active.len() >= MAX_ACTIVE_MACROS {
            return false;
        }
        let (kind, start_empty_check) = match &mac.playback_mode {
            MacroPlaybackMode::NoRepeat => (
                PlaybackKind::NoRepeat {
                    steps: mac.steps.clone(),
                },
                mac.steps.is_empty(),
            ),
            MacroPlaybackMode::RepeatWhileHolding => (
                PlaybackKind::RepeatWhileHolding {
                    steps: mac.steps.clone(),
                    held: true,
                },
                mac.steps.is_empty(),
            ),
            MacroPlaybackMode::Toggle => (
                PlaybackKind::Toggle {
                    steps: mac.steps.clone(),
                },
                mac.steps.is_empty(),
            ),
            MacroPlaybackMode::Sequence {
                press,
                while_held,
                release,
            } => {
                let stage = if !press.is_empty() {
                    SequenceStage::Press
                } else if !while_held.is_empty() {
                    SequenceStage::WhileHeld
                } else {
                    SequenceStage::AwaitRelease
                };
                let all_empty = press.is_empty() && while_held.is_empty() && release.is_empty();
                (
                    PlaybackKind::Sequence {
                        press: press.clone(),
                        while_held: while_held.clone(),
                        release: release.clone(),
                        stage,
                        held: true,
                    },
                    all_empty,
                )
            }
        };
        if start_empty_check {
            self.active.remove(&mac.id);
            return true;
        }
        self.active.insert(
            mac.id.clone(),
            ActiveMacro {
                id: mac.id.clone(),
                kind,
                repeat_delay_ms: u64::from(mac.repeat_delay_ms),
                cursor: 0,
                next_at_ms: now_ms,
                iterations: 0,
                finished: false,
            },
        );
        true
    }

    /// Handles a trigger release for `macro_id` at `now_ms`.
    pub fn trigger_release(&mut self, macro_id: &str, now_ms: u64) {
        let Some(entry) = self.active.get_mut(macro_id) else {
            return;
        };
        match &mut entry.kind {
            PlaybackKind::NoRepeat { .. } | PlaybackKind::Toggle { .. } => {}
            PlaybackKind::RepeatWhileHolding { held, .. } => {
                *held = false;
                if entry.cursor == 0 {
                    entry.finished = true;
                }
            }
            PlaybackKind::Sequence {
                release,
                stage,
                held,
                ..
            } => {
                *held = false;
                if matches!(
                    stage,
                    SequenceStage::WhileHeld | SequenceStage::AwaitRelease
                ) {
                    if release.is_empty() {
                        entry.finished = true;
                    } else {
                        *stage = SequenceStage::Release;
                        entry.cursor = 0;
                        entry.next_at_ms = now_ms;
                    }
                }
            }
        }
    }

    /// Emits all macro steps scheduled at or before `now_ms`, bounded by [`MAX_EVENTS_PER_TICK`].
    pub fn poll(&mut self, now_ms: u64) -> Vec<ScheduledMacroEvent> {
        let mut events = Vec::new();
        let ids: Vec<String> = self.active.keys().cloned().collect();
        for id in ids {
            if events.len() >= MAX_EVENTS_PER_TICK {
                break;
            }
            let Some(entry) = self.active.get_mut(&id) else {
                continue;
            };
            while !entry.finished
                && entry.next_at_ms <= now_ms
                && events.len() < MAX_EVENTS_PER_TICK
            {
                if matches!(
                    entry.kind,
                    PlaybackKind::Sequence {
                        stage: SequenceStage::AwaitRelease,
                        ..
                    }
                ) {
                    break;
                }
                let steps = entry.current_steps();
                if entry.cursor >= steps.len() {
                    let prev_at = entry.next_at_ms;
                    let prev_iter = entry.iterations;
                    entry.advance_end_of_slice();
                    if !entry.finished
                        && entry.next_at_ms == prev_at
                        && entry.iterations > prev_iter
                    {
                        break;
                    }
                    continue;
                }
                let step = steps[entry.cursor];
                entry.cursor += 1;
                let event_time = entry.next_at_ms;
                match step {
                    MacroStep::DelayMs(ms) => {
                        entry.next_at_ms = entry.next_at_ms.saturating_add(u64::from(ms));
                    }
                    other => {
                        events.push(ScheduledMacroEvent {
                            macro_id: entry.id.clone(),
                            at_ms: event_time,
                            step: other,
                        });
                    }
                }
            }
        }
        self.active.retain(|_, entry| !entry.finished);
        events
    }
}
