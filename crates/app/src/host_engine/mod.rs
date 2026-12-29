//! Host / Software Mode runtime engine: button/G-key diversion, G-Shift, macros, and LIGHTSYNC.

pub mod button_dispatcher;
pub mod lightsync;
pub mod macro_scheduler;
pub mod profile_runtime;

pub use button_dispatcher::{ButtonDispatcher, DispatchEvent, GKEY_VIRTUAL_CID_BASE};
pub use lightsync::{
    AudioVisualizer, FrameRateLimiter, MultiDeviceFrame, MultiDeviceSyncAnimator, ScreenSampler,
    SyncPattern, MIN_FRAME_INTERVAL_MS,
};
pub use macro_scheduler::{
    MacroScheduler, ScheduledMacroEvent, MAX_ACTIVE_MACROS, MAX_EVENTS_PER_TICK,
    MAX_REPEAT_ITERATIONS,
};
pub use profile_runtime::{
    apply_auto_switch_rule_to_session, apply_software_profile_to_session, AppliedProfileSummary,
};
