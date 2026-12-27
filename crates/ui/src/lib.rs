//! Presentation state models for LibreGHub screens and trays.

pub mod app_view_state;
pub mod auto_switch_view;
pub mod backup_history_view;
pub mod commit_bar_state;
pub mod control_panel_state;
pub mod device_summary_view;
pub mod import_modal_state;
pub mod import_preview_view;
pub mod safety_banner;
pub mod tray_popover_view;
pub mod v2_scope_notice;

pub use app_view_state::AppViewState;
pub use auto_switch_view::{AutoSwitchRuleView, AutoSwitchViewState};
pub use backup_history_view::{BackupEntryView, BackupHistoryViewState};
pub use commit_bar_state::CommitBarState;
pub use control_panel_state::ControlPanelState;
pub use device_summary_view::DeviceSummaryView;
pub use import_modal_state::{ImportModalPhase, ImportModalState};
pub use import_preview_view::{ImportPreviewRow, ImportPreviewView};
pub use safety_banner::{BannerSeverity, SafetyBanner};
pub use tray_popover_view::{TrayDeviceRow, TrayPopoverView};
pub use v2_scope_notice::V2ScopeNotice;
