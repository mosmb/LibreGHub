//! Searchable index and selection state for the global Quick Find overlay.

use domain::DeviceKind;

use crate::{ControlPanelState, DeviceSummaryView, Route, StudioTab};

/// Navigation or action triggered when executing a [`QuickFindItem`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickFindTarget {
    /// Navigate directly to a top-level route or device studio tab.
    OpenRoute(Route),
    /// Open the read-only Logitech G HUB import modal.
    OpenImportModal,
    /// Synchronize lighting across every connected RGB device.
    SyncAllLighting,
    /// Toggle automatic foreground-app profile switching.
    ToggleAutoSwitch,
    /// Open a mouse's Sensitivity tab with the Advanced Sensor section expanded.
    ExpandAdvancedSensor(String),
}

/// Single searchable entry shown in the Global Quick Find overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickFindItem {
    /// Primary result label.
    pub title: String,
    /// Quiet context subtitle (device name or destination).
    pub subtitle: String,
    /// Additional lowercase search terms matching this item.
    pub keywords: Vec<String>,
    /// Destination executed when selected.
    pub target: QuickFindTarget,
}

/// Query, index, and keyboard selection state for the Global Quick Find overlay.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuickFindState {
    /// Current user search query.
    pub query: String,
    /// Selected index within the current [`Self::filtered_items`] slice.
    pub selected_index: usize,
    /// Pre-built list of searchable destinations.
    pub items: Vec<QuickFindItem>,
}

impl QuickFindState {
    /// Builds a Quick Find index covering connected devices, supported tabs, and global actions.
    #[must_use]
    pub fn build_index(devices: &[(&DeviceSummaryView, Option<&ControlPanelState>)]) -> Self {
        let mut items = Vec::new();

        for (summary, panel) in devices {
            let short_name = summary
                .name
                .strip_prefix("Logitech ")
                .unwrap_or(&summary.name);
            let default_tab = StudioTab::default_for_kind(summary.kind);
            let kind_word = match summary.kind {
                DeviceKind::Mouse => "mouse",
                DeviceKind::Keyboard => "keyboard",
                DeviceKind::Headset => "headset",
            };

            items.push(QuickFindItem {
                title: short_name.to_string(),
                subtitle: format!("Open {kind_word} studio"),
                keywords: vec![
                    summary.name.to_lowercase(),
                    kind_word.to_string(),
                    "device".to_string(),
                    "gear".to_string(),
                ],
                target: QuickFindTarget::OpenRoute(Route::DeviceStudio {
                    device_id: summary.id.clone(),
                    tab: default_tab,
                }),
            });

            let supports_profiles = panel.is_some_and(|p| p.supports_onboard_profiles);
            let supports_power = panel.is_some_and(|p| p.supports_auto_power_off)
                || summary.battery_percentage.is_some();

            for tab in StudioTab::tabs_for_device(summary.kind, supports_profiles, supports_power) {
                items.push(build_tab_item(summary, short_name, tab, *panel));
            }

            if summary.kind == DeviceKind::Mouse
                && panel.is_some_and(|p| p.supports_independent_xy || p.supports_lod)
            {
                items.push(QuickFindItem {
                    title: "Lift-off Distance & Split X/Y".to_string(),
                    subtitle: format!("{short_name} · Advanced Sensor"),
                    keywords: vec![
                        summary.name.to_lowercase(),
                        kind_word.to_string(),
                        "lod".to_string(),
                        "lift off".to_string(),
                        "split".to_string(),
                        "independent".to_string(),
                        "xy".to_string(),
                        "sensor".to_string(),
                        "dpi".to_string(),
                    ],
                    target: QuickFindTarget::ExpandAdvancedSensor(summary.id.clone()),
                });
            }
        }

        items.extend([
            QuickFindItem {
                title: "Home".to_string(),
                subtitle: "Connected gear overview".to_string(),
                keywords: vec![
                    "home".into(),
                    "gear".into(),
                    "devices".into(),
                    "overview".into(),
                ],
                target: QuickFindTarget::OpenRoute(Route::Home),
            },
            QuickFindItem {
                title: "Auto-Switch Game Rules".to_string(),
                subtitle: "Automation".to_string(),
                keywords: vec![
                    "automation".into(),
                    "auto-switch".into(),
                    "auto switch".into(),
                    "rules".into(),
                    "game".into(),
                ],
                target: QuickFindTarget::OpenRoute(Route::Automation),
            },
            QuickFindItem {
                title: "Toggle Auto-Switch".to_string(),
                subtitle: "Automation · Pause or resume game rules".to_string(),
                keywords: vec![
                    "toggle".into(),
                    "pause".into(),
                    "resume".into(),
                    "auto".into(),
                ],
                target: QuickFindTarget::ToggleAutoSwitch,
            },
            QuickFindItem {
                title: "Sync All Lighting".to_string(),
                subtitle: "Apply lighting across every connected RGB device".to_string(),
                keywords: vec![
                    "sync".into(),
                    "rgb".into(),
                    "lightsync".into(),
                    "lighting".into(),
                ],
                target: QuickFindTarget::SyncAllLighting,
            },
            QuickFindItem {
                title: "Import from Logitech G HUB".to_string(),
                subtitle: "Read-only local settings.db import".to_string(),
                keywords: vec![
                    "import".into(),
                    "ghub".into(),
                    "g hub".into(),
                    "settings.db".into(),
                ],
                target: QuickFindTarget::OpenImportModal,
            },
            QuickFindItem {
                title: "Low-Battery Alert & Startup".to_string(),
                subtitle: "Settings".to_string(),
                keywords: vec![
                    "settings".into(),
                    "battery".into(),
                    "alert".into(),
                    "startup".into(),
                    "login".into(),
                    "updates".into(),
                    "diagnostics".into(),
                    "privacy".into(),
                ],
                target: QuickFindTarget::OpenRoute(Route::Settings),
            },
        ]);

        Self {
            query: String::new(),
            selected_index: 0,
            items,
        }
    }

    /// Returns items matching all whitespace-separated query tokens (case-insensitive).
    #[must_use]
    pub fn filtered_items(&self) -> Vec<&QuickFindItem> {
        let tokens: Vec<String> = self
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        if tokens.is_empty() {
            return self.items.iter().collect();
        }
        self.items
            .iter()
            .filter(|item| {
                let title = item.title.to_lowercase();
                let subtitle = item.subtitle.to_lowercase();
                tokens.iter().all(|tok| {
                    title.contains(tok)
                        || subtitle.contains(tok)
                        || item
                            .keywords
                            .iter()
                            .any(|kw| kw.to_lowercase().contains(tok))
                })
            })
            .collect()
    }

    /// Returns the currently highlighted item inside [`Self::filtered_items`].
    #[must_use]
    pub fn selected_item(&self) -> Option<&QuickFindItem> {
        let items = self.filtered_items();
        if items.is_empty() {
            return None;
        }
        items.get(self.selected_index.min(items.len() - 1)).copied()
    }

    /// Moves [`Self::selected_index`] by `delta`, clamped to the filtered result bounds.
    pub fn move_selection(&mut self, delta: isize) {
        let len = self.filtered_items().len();
        if len == 0 {
            self.selected_index = 0;
            return;
        }
        let clamped = self.selected_index.min(len - 1);
        self.selected_index = clamped.saturating_add_signed(delta).min(len - 1);
    }

    /// Appends a character to the search query and resets selection to the top match.
    pub fn push_char(&mut self, ch: char) {
        self.query.push(ch);
        self.selected_index = 0;
    }

    /// Removes the last character from the search query and resets selection to the top match.
    pub fn pop_char(&mut self) {
        self.query.pop();
        self.selected_index = 0;
    }

    /// Clears the search query and resets selection to the first item.
    pub fn clear(&mut self) {
        self.query.clear();
        self.selected_index = 0;
    }
}

fn build_tab_item(
    summary: &DeviceSummaryView,
    short_name: &str,
    tab: StudioTab,
    panel: Option<&ControlPanelState>,
) -> QuickFindItem {
    let kind_word = match summary.kind {
        DeviceKind::Mouse => "mouse",
        DeviceKind::Keyboard => "keyboard",
        DeviceKind::Headset => "headset",
    };
    let (title, mut keywords): (&str, Vec<String>) = match tab {
        StudioTab::MouseSensitivity => (
            "Sensitivity & DPI Stages",
            vec!["sensitivity", "dpi", "stages", "polling", "hz"]
                .into_iter()
                .map(String::from)
                .collect(),
        ),
        StudioTab::MouseButtons => (
            "Mouse Buttons & Macro Builder",
            vec!["buttons", "remap", "macros", "macro", "shortcuts"]
                .into_iter()
                .map(String::from)
                .collect(),
        ),
        StudioTab::KeyboardLighting => {
            let mut kw: Vec<String> = vec!["lighting", "rgb", "lightsync", "brightness", "color"]
                .into_iter()
                .map(String::from)
                .collect();
            if panel.is_some_and(|p| p.supports_per_key_rgb) {
                kw.push("paint keys".into());
                kw.push("per-key".into());
                kw.push("theme".into());
            }
            let title = if panel.is_some_and(|p| p.supports_per_key_rgb) {
                "Keyboard Lighting & Paint Keys"
            } else {
                "Keyboard Lighting"
            };
            (title, kw)
        }
        StudioTab::KeyboardKeys => {
            let mut kw: Vec<String> = vec!["keys", "remap", "macros", "macro"]
                .into_iter()
                .map(String::from)
                .collect();
            if panel.is_some_and(|p| p.supports_game_mode) {
                kw.push("game mode".into());
            }
            if panel.is_some_and(|p| p.supports_fn_inversion) {
                kw.push("fn".into());
                kw.push("inversion".into());
            }
            ("Keys, Macros & Controls", kw)
        }
        StudioTab::HeadsetSound => {
            let mut kw = vec!["sound".into(), "audio".into()];
            if panel.is_some_and(|p| p.supports_headset_eq) {
                kw.push("eq".into());
                kw.push("equalizer".into());
            }
            if panel.is_some_and(|p| p.supports_sidetone) {
                kw.push("sidetone".into());
                kw.push("mic".into());
            }
            let title = if panel.is_some_and(|p| p.supports_headset_eq) {
                "Headset Equalizer & Sidetone"
            } else {
                "Headset Sound & Sidetone"
            };
            (title, kw)
        }
        StudioTab::HeadsetPower => {
            if panel.is_some_and(|p| p.supports_auto_power_off) {
                (
                    "Headset Auto Sleep & Power",
                    vec!["power", "sleep", "auto off", "auto sleep", "battery"]
                        .into_iter()
                        .map(String::from)
                        .collect(),
                )
            } else {
                (
                    "Headset Power & Battery",
                    vec!["power", "battery"]
                        .into_iter()
                        .map(String::from)
                        .collect(),
                )
            }
        }
        StudioTab::Profiles => (
            "Restore Backup & Export JSON",
            vec![
                "profiles", "slots", "onboard", "backup", "restore", "export", "json",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
        ),
    };

    keywords.push(kind_word.to_string());
    keywords.push(summary.name.to_lowercase());

    QuickFindItem {
        title: title.to_string(),
        subtitle: format!("{short_name} · {}", tab.label()),
        keywords,
        target: QuickFindTarget::OpenRoute(Route::DeviceStudio {
            device_id: summary.id.clone(),
            tab,
        }),
    }
}
