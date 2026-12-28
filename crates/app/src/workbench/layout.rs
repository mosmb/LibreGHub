//! Workbench layout constants, interactive hit targets, and hardware schematic maps.

use domain::{
    AutoPowerOffTimeout, ButtonAction, HeadsetEqPreset, LiftOffDistance, MacroStep, PerKeyPreset,
    PollingRate,
};
use ui::{ActionCategory, Route, StudioTab};
use win32_shell::ShellRect;

/// Rich preset actions assignable from the Workbench button/key editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonActionPreset {
    /// Restore factory default behavior.
    Default,
    /// Disable the control completely.
    Disabled,
    /// Standard mouse buttons `1..=5`.
    MouseButton(u8),
    /// Consumer/Media Play/Pause (`0x00CD`).
    MediaPlayPause,
    /// Consumer/Media Mute (`0x00E2`).
    MediaMute,
    /// Consumer/Media Volume Up (`0x00E9`).
    MediaVolUp,
    /// Consumer/Media Volume Down (`0x00EA`).
    MediaVolDown,
    /// Consumer/Media Next Track (`0x00B5`).
    MediaNext,
    /// Consumer/Media Previous Track (`0x00B6`).
    MediaPrev,
    /// Cycle DPI stages.
    DpiCycle,
    /// Hold-to-shift DPI stage.
    DpiShift,
    /// Next DPI stage.
    DpiUp,
    /// Previous DPI stage.
    DpiDown,
    /// Cycle onboard profiles.
    ProfileCycle,
    /// `Ctrl+C` shortcut.
    CtrlC,
    /// `Ctrl+V` shortcut.
    CtrlV,
    /// `Alt+Tab` shortcut.
    AltTab,
    /// `F13` extra function key.
    F13,
    /// `F14` extra function key.
    F14,
    /// Push-to-Talk (`Ctrl+Shift+M`).
    PushToTalk,
    /// Bind to onboard macro sector slot 1.
    MacroSlot1,
}

impl ButtonActionPreset {
    /// Compact preset list for mouse button editor pills.
    pub const MOUSE_PRESETS: [Self; 11] = [
        Self::Default,
        Self::DpiCycle,
        Self::DpiShift,
        Self::ProfileCycle,
        Self::MediaPlayPause,
        Self::MediaMute,
        Self::CtrlC,
        Self::CtrlV,
        Self::F13,
        Self::PushToTalk,
        Self::Disabled,
    ];

    /// Compact preset list for keyboard key remap pills.
    pub const KEY_PRESETS: [Self; 9] = [
        Self::Default,
        Self::CtrlC,
        Self::CtrlV,
        Self::AltTab,
        Self::F13,
        Self::MediaPlayPause,
        Self::MediaMute,
        Self::MacroSlot1,
        Self::Disabled,
    ];

    /// Action category used by button and key filter pills.
    #[must_use]
    pub const fn category(self) -> ActionCategory {
        match self {
            Self::Default | Self::Disabled => ActionCategory::Standard,
            Self::MouseButton(_)
            | Self::DpiCycle
            | Self::DpiShift
            | Self::DpiUp
            | Self::DpiDown
            | Self::ProfileCycle => ActionCategory::Mouse,
            Self::MediaPlayPause
            | Self::MediaMute
            | Self::MediaVolUp
            | Self::MediaVolDown
            | Self::MediaNext
            | Self::MediaPrev => ActionCategory::Media,
            Self::CtrlC | Self::CtrlV | Self::AltTab | Self::F13 | Self::F14 | Self::PushToTalk => {
                ActionCategory::Shortcuts
            }
            Self::MacroSlot1 => ActionCategory::Macros,
        }
    }

    /// Mouse action presets belonging to `category`.
    #[must_use]
    pub fn mouse_presets_for(category: ActionCategory) -> &'static [Self] {
        match category {
            ActionCategory::Standard => &[Self::Default, Self::Disabled],
            ActionCategory::Mouse => &[
                Self::MouseButton(1),
                Self::MouseButton(2),
                Self::MouseButton(3),
                Self::MouseButton(4),
                Self::MouseButton(5),
                Self::DpiCycle,
                Self::DpiShift,
                Self::DpiUp,
                Self::DpiDown,
                Self::ProfileCycle,
            ],
            ActionCategory::Media => &[
                Self::MediaPlayPause,
                Self::MediaNext,
                Self::MediaPrev,
                Self::MediaVolUp,
                Self::MediaVolDown,
                Self::MediaMute,
            ],
            ActionCategory::Shortcuts => &[
                Self::CtrlC,
                Self::CtrlV,
                Self::AltTab,
                Self::F13,
                Self::F14,
                Self::PushToTalk,
            ],
            ActionCategory::Macros => &[Self::MacroSlot1],
        }
    }

    /// Keyboard key action presets belonging to `category`.
    #[must_use]
    pub fn key_presets_for(category: ActionCategory) -> &'static [Self] {
        match category {
            ActionCategory::Standard => &[Self::Default, Self::Disabled],
            ActionCategory::Mouse => &[Self::DpiCycle, Self::ProfileCycle],
            ActionCategory::Media => &[
                Self::MediaPlayPause,
                Self::MediaNext,
                Self::MediaPrev,
                Self::MediaVolUp,
                Self::MediaVolDown,
                Self::MediaMute,
            ],
            ActionCategory::Shortcuts => &[
                Self::CtrlC,
                Self::CtrlV,
                Self::AltTab,
                Self::F13,
                Self::F14,
                Self::PushToTalk,
            ],
            ActionCategory::Macros => &[Self::MacroSlot1],
        }
    }

    /// Human-readable label shown inside action picker pills.
    #[must_use]
    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Disabled => "Disabled",
            Self::MouseButton(1) => "Mouse 1",
            Self::MouseButton(2) => "Mouse 2",
            Self::MouseButton(3) => "Mouse 3",
            Self::MouseButton(4) => "Mouse 4",
            Self::MouseButton(5) => "Mouse 5",
            Self::MouseButton(_) => "Mouse",
            Self::MediaPlayPause => "Play / Pause",
            Self::MediaMute => "Mute Audio",
            Self::MediaVolUp => "Volume Up",
            Self::MediaVolDown => "Volume Down",
            Self::MediaNext => "Next Track",
            Self::MediaPrev => "Previous Track",
            Self::DpiCycle => "DPI Cycle",
            Self::DpiShift => "DPI Shift",
            Self::DpiUp => "DPI Up",
            Self::DpiDown => "DPI Down",
            Self::ProfileCycle => "Profile Cycle",
            Self::CtrlC => "Copy (Ctrl+C)",
            Self::CtrlV => "Paste (Ctrl+V)",
            Self::AltTab => "Switch App (Alt+Tab)",
            Self::F13 => "F13",
            Self::F14 => "F14",
            Self::PushToTalk => "Push-to-Talk",
            Self::MacroSlot1 => "Macro Slot 1",
        }
    }

    /// Short pill label for the Workbench button/key editor.
    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Default => "DEF",
            Self::Disabled => "OFF",
            Self::MouseButton(1) => "MB1",
            Self::MouseButton(2) => "MB2",
            Self::MouseButton(3) => "MB3",
            Self::MouseButton(4) => "MB4",
            Self::MouseButton(5) => "MB5",
            Self::MouseButton(_) => "MB",
            Self::MediaPlayPause => "PLAY",
            Self::MediaMute => "MUTE",
            Self::MediaVolUp => "VOL+",
            Self::MediaVolDown => "VOL-",
            Self::MediaNext => "NEXT",
            Self::MediaPrev => "PREV",
            Self::DpiCycle => "DPI",
            Self::DpiShift => "SHIFT",
            Self::DpiUp => "DPI+",
            Self::DpiDown => "DPI-",
            Self::ProfileCycle => "PROF",
            Self::CtrlC => "C+C",
            Self::CtrlV => "C+V",
            Self::AltTab => "A+TAB",
            Self::F13 => "F13",
            Self::F14 => "F14",
            Self::PushToTalk => "PTT",
            Self::MacroSlot1 => "MACRO",
        }
    }

    /// Converts this preset into its typed domain [`ButtonAction`].
    #[must_use]
    pub fn to_action(self) -> ButtonAction {
        match self {
            Self::Default => ButtonAction::Default,
            Self::Disabled => ButtonAction::Disabled,
            Self::MouseButton(n) => ButtonAction::MouseButton(n),
            Self::MediaPlayPause => ButtonAction::ConsumerControl(0x00CD),
            Self::MediaMute => ButtonAction::ConsumerControl(0x00E2),
            Self::MediaVolUp => ButtonAction::ConsumerControl(0x00E9),
            Self::MediaVolDown => ButtonAction::ConsumerControl(0x00EA),
            Self::MediaNext => ButtonAction::ConsumerControl(0x00B5),
            Self::MediaPrev => ButtonAction::ConsumerControl(0x00B6),
            Self::DpiCycle => ButtonAction::DpiCycle,
            Self::DpiShift => ButtonAction::DpiShift,
            Self::DpiUp => ButtonAction::DpiUp,
            Self::DpiDown => ButtonAction::DpiDown,
            Self::ProfileCycle => ButtonAction::ProfileCycle,
            Self::CtrlC => ButtonAction::KeyCombo {
                modifiers: 0x01,
                usage: 0x06,
            },
            Self::CtrlV => ButtonAction::KeyCombo {
                modifiers: 0x01,
                usage: 0x19,
            },
            Self::AltTab => ButtonAction::KeyCombo {
                modifiers: 0x04,
                usage: 0x2B,
            },
            Self::F13 => ButtonAction::KeyCombo {
                modifiers: 0x00,
                usage: 0x68,
            },
            Self::F14 => ButtonAction::KeyCombo {
                modifiers: 0x00,
                usage: 0x69,
            },
            Self::PushToTalk => ButtonAction::KeyCombo {
                modifiers: 0x03,
                usage: 0x10,
            },
            Self::MacroSlot1 => ButtonAction::MacroRef("page6:off0".to_string()),
        }
    }
}

/// Logical 96-DPI compact desktop window width.
pub const DEFAULT_WINDOW_WIDTH: f32 = 1040.0;
/// Logical 96-DPI compact desktop window height.
pub const DEFAULT_WINDOW_HEIGHT: f32 = 680.0;
/// Logical 96-DPI Nocturne default desktop window width.
pub const NOCTURNE_DEFAULT_WIDTH: f32 = 1280.0;
/// Logical 96-DPI Nocturne default desktop window height.
pub const NOCTURNE_DEFAULT_HEIGHT: f32 = 800.0;
/// Logical width threshold below which Studio 2-column splits stack vertically.
pub const STUDIO_STACK_WIDTH: f32 = 1060.0;
/// Logical width threshold below which the split pane collapses to a single column.
pub const STACK_BREAKPOINT_WIDTH: f32 = 860.0;
/// DPI/text scale threshold at or above which shell and split panes stack vertically.
pub const STACK_DPI_SCALE: f32 = 1.5;
/// Collapsed left icon rail logical width.
pub const RAIL_COLLAPSED_WIDTH: f32 = 72.0;
/// Expanded left navigation rail logical width.
pub const RAIL_EXPANDED_WIDTH: f32 = 224.0;
/// Full-width Nocturne top bar height.
pub const TOP_BAR_HEIGHT: f32 = 64.0;
/// Full-width Nocturne slim bottom status bar height.
pub const BOTTOM_BAR_HEIGHT: f32 = 40.0;
/// Full-width amber read-only safety strip height when active.
pub const READ_ONLY_BANNER_HEIGHT: f32 = 38.0;
/// Maximum logical width for inner workspace content on wide/ultrawide displays.
pub const CONTENT_MAX_WIDTH: f32 = 1320.0;
/// Maximum logical width for the interactive TKL keyboard schematic.
pub const TKL_MAX_WIDTH: f32 = 960.0;
/// Logical width of the centered Global Quick Find modal.
pub const QUICK_FIND_WIDTH: f32 = 560.0;
/// Fixed left device rail logical width (legacy alias for tests).
pub const RAIL_WIDTH: f32 = RAIL_COLLAPSED_WIDTH;
/// Maximum logical width for the inner controls card stack.
pub const MAX_CONTROLS_CONTENT_WIDTH: f32 = CONTENT_MAX_WIDTH;

/// Cached viewport geometry and dynamic scroll ceilings updated on each main render pass.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ScrollBounds {
    /// Physical bounds of the left device rail (empty when stacked).
    pub rail_rect: ShellRect,
    /// Maximum logical vertical scroll offset for the left device rail.
    pub rail_max_scroll: f32,
    /// Physical bounds of the right controls pane.
    pub controls_rect: ShellRect,
    /// Maximum logical vertical scroll offset for the right controls pane.
    pub controls_max_scroll: f32,
}

/// Conservative Windows native text width estimate (`Segoe UI` / `Segoe UI Semibold` / `Consolas`)
/// used to size pills, buttons, and headers so GDI never triggers `DT_END_ELLIPSIS`.
#[must_use]
pub fn measure_native_text_width(text: &str, size_px: f32, monospace: bool) -> f32 {
    if monospace {
        return text.chars().count() as f32 * size_px * 0.60;
    }
    text.chars()
        .map(|ch| {
            if matches!(ch, 'm' | 'w' | 'M' | 'W' | '→' | '←' | '●') {
                0.80
            } else if matches!(
                ch,
                ' ' | 'i' | 'l' | 'I' | '!' | '.' | ',' | ':' | ';' | '·'
            ) {
                0.32
            } else if ch.is_ascii_uppercase() || ch == '%' || ch == '+' {
                0.70
            } else if ch.is_ascii_digit() {
                0.58
            } else {
                0.56
            }
        })
        .sum::<f32>()
        * size_px
}
/// Logical titlebar height.
pub const TITLEBAR_HEIGHT: f32 = TOP_BAR_HEIGHT;
/// Logical System Tray popover width.
pub const TRAY_POPOVER_WIDTH: f32 = 356.0;
/// Logical import modal maximum width.
pub const IMPORT_MODAL_MAX_WIDTH: f32 = 640.0;
/// Upper DPI slider ceiling matching HERO 25K / HERO 2 sensors in 50 DPI increments.
pub const DPI_SLIDER_MAX: u16 = 25_600;

/// Interactive zones on the Logitech G PRO X LIGHTSPEED mouse blueprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseZone {
    /// Primary left click (`LMB`).
    Lmb,
    /// Secondary right click (`RMB`).
    Rmb,
    /// Middle scroll wheel click (`MID`).
    Mid,
    /// Side forward button (`G5`).
    G5,
    /// Side back button (`G4`).
    G4,
}

impl MouseZone {
    /// Ordered list of all 5 clickable schematic zones.
    pub const ALL: [Self; 5] = [Self::Lmb, Self::Rmb, Self::Mid, Self::G5, Self::G4];

    /// HID++ `0x1B04` control ID bound to this zone.
    #[must_use]
    pub const fn control_id(self) -> u16 {
        match self {
            Self::Lmb => 0x0050,
            Self::Rmb => 0x0051,
            Self::Mid => 0x0052,
            Self::G4 => 0x0053,
            Self::G5 => 0x0056,
        }
    }

    /// Short callout label rendered on the vector schematic.
    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Lmb => "LMB",
            Self::Rmb => "RMB",
            Self::Mid => "MID",
            Self::G5 => "G5",
            Self::G4 => "G4",
        }
    }

    /// Descriptive physical button label for the Button Mapping card.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Lmb => "Left Click (LMB)",
            Self::Rmb => "Right Click (RMB)",
            Self::Mid => "Middle Scroll Click",
            Self::G5 => "Side Forward (G5)",
            Self::G4 => "Side Back (G4)",
        }
    }
}

/// Interactive button/control action target associated with a screen rectangle.
#[derive(Debug, Clone, PartialEq)]
pub enum HitTarget {
    /// Titlebar `Import G HUB` action button.
    OpenImportModal,
    /// Toggle left navigation rail (`72 px` <-> `224 px`).
    ToggleSidebar,
    /// Navigate to a top-level shell route.
    Navigate(Route),
    /// Select the featured device index inside the Home Hero showcase card.
    SelectHeroDevice(usize),
    /// Run the Hero secondary quick action for `device_id`.
    HeroQuickAction(String),
    /// Switch active tab inside the current Device Studio.
    SelectStudioTab(StudioTab),
    /// Expand or collapse Mouse `Advanced Sensor` controls.
    ToggleAdvancedSensor,
    /// Filter button/key action presets by category.
    SelectActionCategory(ActionCategory),
    /// Open the global Quick Find overlay.
    OpenQuickFind,
    /// Close the global Quick Find overlay.
    CloseQuickFind,
    /// Execute a filtered Quick Find row by visible index.
    ExecuteQuickFindHit(usize),
    /// Expand or collapse Settings `Hardware Diagnostics`.
    ToggleHardwareDiagnostics,
    /// Export an anonymized diagnostics report.
    ExportBugReport,
    /// Titlebar `Tray` / minimize-to-tray button.
    MinimizeToTray,
    /// Select a device in the left rail by ID.
    SelectDevice(String),
    /// Select an onboard profile slot by zero-based index.
    SelectSlot(u8),
    /// Select an active DPI stage index (`0..=4`).
    SelectDpiStage(u8),
    /// Interactive DPI slider track (physical rect stored alongside).
    DpiSlider {
        /// Horizontal slider track bounds.
        track: ShellRect,
    },
    /// Toggle independent X/Y DPI editing (`0x2202`).
    ToggleLinkXy,
    /// Interactive Y-axis DPI slider track (`0x2202` split mode).
    DpiYSlider {
        /// Horizontal slider track bounds.
        track: ShellRect,
    },
    /// Select a `0x2202` sensor lift-off distance (`LOD`) preset.
    SelectLod(LiftOffDistance),
    /// Select a USB polling rate button.
    SelectPollingRate(PollingRate),
    /// One-click restore of the latest pre-write onboard backup.
    RestoreLatestBackup,
    /// Export the active onboard profile as a portable JSON envelope.
    ExportProfileJson,
    /// Import a portable JSON profile envelope (or backup JSON).
    ImportProfileJson,
    /// Select a built-in hardware headset EQ preset (`0x8310`).
    SelectHeadsetEqPreset(HeadsetEqPreset),
    /// Increment or decrement a single hardware headset EQ band gain (`0x8310`).
    AdjustHeadsetEqBand {
        /// Zero-based EQ band index.
        band_index: usize,
        /// Signed gain step in dB (`+1` or `-1`).
        delta_db: i8,
    },
    /// Interactive vertical slider for a hardware headset EQ band (`0x8310`).
    HeadsetEqBandSlider {
        /// Zero-based EQ band index.
        band_index: usize,
        /// Vertical track bounds (`y` = `+max_db`, `bottom()` = `-min_db`).
        track: ShellRect,
    },
    /// Select a headset auto-power-off timeout (`0x1F20` v2+).
    SelectAutoPowerOff(AutoPowerOffTimeout),
    /// Select a clickable mouse schematic zone.
    SelectMouseZone(MouseZone),
    /// Cycle the onboard button action bound to the selected mouse zone.
    CycleMouseButtonAction,
    /// Assign a rich action preset to the selected mouse zone.
    SelectMouseActionPreset(ButtonActionPreset),
    /// Append a bytecode step to the draft onboard macro editor.
    AddMacroStep(MacroStep),
    /// Clear all draft steps in the onboard macro editor.
    ClearMacroSteps,
    /// Commit the draft macro bytecode to the active onboard macro sector (`0x8100`).
    SaveMacroSector,
    /// Select a clickable keycap inside the G915 X TKL schematic.
    SelectTklKey(usize),
    /// Select a LIGHTSYNC RGB lighting mode (`0=Solid, 1=Breathing, 2=ColorCycle, 3=Off`).
    SelectLightingMode(u8),
    /// Select a `0x8081` per-key RGB preset pill.
    SelectPerKeyPreset(PerKeyPreset),
    /// Toggle interactive per-key RGB paint mode (`0x8081`).
    TogglePerKeyPaintMode,
    /// Save the currently painted per-key RGB map as a custom theme.
    SaveCustomPerKeyTheme,
    /// Apply a saved custom per-key RGB theme by name.
    SelectCustomPerKeyTheme(String),
    /// Toggle a single USB HID usage in keyboard Game Mode (`0x4521`/`0x4522`).
    ToggleGameModeKey(u8),
    /// Re-enable all keyboard Game Mode keys.
    EnableAllGameModeKeys,
    /// Toggle keyboard Fn-key inversion (`0x40A0`/`0x40A2`/`0x40A3`).
    ToggleFnInversion,
    /// Select one of the 7 preset LIGHTSYNC color swatches.
    SelectLightingSwatch(usize),
    /// Interactive RGB brightness slider track (`0..=100`).
    BrightnessSlider {
        /// Horizontal slider track bounds.
        track: ShellRect,
    },
    /// Cycle the onboard binding for the currently selected keyboard key.
    CycleKeyAction,
    /// Assign a rich action preset to the currently selected keyboard key.
    SelectKeyActionPreset(ButtonActionPreset),
    /// Interactive headset sidetone slider track (`0..=100`).
    SidetoneSlider {
        /// Horizontal slider track bounds.
        track: ShellRect,
    },
    /// Commit bar `Revert` button.
    RevertChanges,
    /// Commit bar `Backup & Write Onboard` primary button.
    CommitOnboard,
    /// Empty-state `Rescan HID` button.
    RescanDevices,
    /// Import modal close / `Back to Devices` button.
    CloseImportModal,
    /// Import modal `Browse...` / `Choose settings.db...` button.
    BrowseImportFile,
    /// Toggle a single profile row checkbox in the import modal.
    ToggleImportRow(usize),
    /// Primary import CTA (`Import N profile(s)` / `Open Devices`).
    ExecuteImport,
    /// Tray popover quick DPI stage switch.
    TraySelectDpi {
        /// Target device ID.
        device_id: String,
        /// Target stage index.
        stage_index: u8,
    },
    /// Tray popover quick onboard slot switch.
    TraySelectSlot {
        /// Target device ID.
        device_id: String,
        /// Target slot index.
        slot: u8,
    },
    /// Tray popover one-click keyboard RGB toggle.
    TrayToggleRgb {
        /// Target device ID.
        device_id: String,
    },
    /// Tray popover `Open LibreGHub` button.
    TrayOpenMain,
    /// Tray popover `Import` button.
    TrayOpenImport,
    /// Tray popover `Quit` button.
    TrayQuit,
    /// Automation card master auto-switch ON/OFF toggle.
    ToggleAutoSwitch,
    /// Automation card rule row toggle by rule ID.
    ToggleAutoSwitchRule(String),
    /// Automation card `Start with Windows (tray)` ON/OFF toggle.
    ToggleStartWithWindows,
    /// Multi-device LIGHTSYNC RGB sync trigger (`SYNC ALL RGB`).
    SyncLightingAllDevices,
    /// Low-battery alert threshold pill (`None` = OFF, `Some(pct)` = enabled at `pct`).
    SelectBatteryAlertThreshold(Option<u8>),
    /// Manual opt-in update check button (`CHECK UPDATES`).
    CheckForUpdates,
}

/// Clickable region emitted by the renderer for pointer hit-testing.
#[derive(Debug, Clone, PartialEq)]
pub struct HitRegion {
    /// Physical pixel bounds of this control.
    pub rect: ShellRect,
    /// Semantic target triggered on pointer press.
    pub target: HitTarget,
    /// Whether the control is enabled (`false` when locked in read-only mode).
    pub enabled: bool,
}

impl HitRegion {
    /// Creates a new hit region.
    #[must_use]
    pub const fn new(rect: ShellRect, target: HitTarget, enabled: bool) -> Self {
        Self {
            rect,
            target,
            enabled,
        }
    }
}

/// Resolves the topmost matching enabled [`HitRegion`] at `(x, y)`.
#[must_use]
pub fn hit_test(regions: &[HitRegion], x: f32, y: f32) -> Option<&HitRegion> {
    regions
        .iter()
        .rev()
        .find(|region| region.rect.contains(x, y))
}

/// Single keycap descriptor for the compact G915 X LIGHTSPEED TKL schematic matrix.
#[derive(Debug, Clone, Copy)]
pub struct TklKeySpec {
    /// Short keycap legend (`ESC`, `W`, `SPC`, etc.).
    pub label: &'static str,
    /// HID++ `0x1B04` synthetic control ID for remap binding lookup.
    pub control_id: u16,
    /// Row index (`0..=5`).
    pub row: u8,
    /// Relative horizontal offset in key units.
    pub col_u: f32,
    /// Width in key units.
    pub width_u: f32,
}

/// Simplified full-width TKL keycap layout (6 rows × 18.5 units) matching G915 X TKL geometry.
pub const TKL_KEYS: &[TklKeySpec] = &[
    TklKeySpec {
        label: "ESC",
        control_id: 0x0101,
        row: 0,
        col_u: 0.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F1",
        control_id: 0x0102,
        row: 0,
        col_u: 1.5,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F2",
        control_id: 0x0103,
        row: 0,
        col_u: 2.5,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F3",
        control_id: 0x0104,
        row: 0,
        col_u: 3.5,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F4",
        control_id: 0x0105,
        row: 0,
        col_u: 4.5,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F5",
        control_id: 0x0106,
        row: 0,
        col_u: 6.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F6",
        control_id: 0x0107,
        row: 0,
        col_u: 7.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F7",
        control_id: 0x0108,
        row: 0,
        col_u: 8.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F8",
        control_id: 0x0109,
        row: 0,
        col_u: 9.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F9",
        control_id: 0x010A,
        row: 0,
        col_u: 10.5,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F10",
        control_id: 0x010B,
        row: 0,
        col_u: 11.5,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F11",
        control_id: 0x010C,
        row: 0,
        col_u: 12.5,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F12",
        control_id: 0x010D,
        row: 0,
        col_u: 13.5,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "PRT",
        control_id: 0x010E,
        row: 0,
        col_u: 15.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "SCR",
        control_id: 0x010F,
        row: 0,
        col_u: 16.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "PAU",
        control_id: 0x0110,
        row: 0,
        col_u: 17.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "`",
        control_id: 0x0111,
        row: 1,
        col_u: 0.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "1",
        control_id: 0x0112,
        row: 1,
        col_u: 1.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "2",
        control_id: 0x0113,
        row: 1,
        col_u: 2.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "3",
        control_id: 0x0114,
        row: 1,
        col_u: 3.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "4",
        control_id: 0x0115,
        row: 1,
        col_u: 4.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "5",
        control_id: 0x0116,
        row: 1,
        col_u: 5.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "6",
        control_id: 0x0117,
        row: 1,
        col_u: 6.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "7",
        control_id: 0x0118,
        row: 1,
        col_u: 7.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "8",
        control_id: 0x0119,
        row: 1,
        col_u: 8.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "9",
        control_id: 0x011A,
        row: 1,
        col_u: 9.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "0",
        control_id: 0x011B,
        row: 1,
        col_u: 10.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "-",
        control_id: 0x011C,
        row: 1,
        col_u: 11.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "=",
        control_id: 0x011D,
        row: 1,
        col_u: 12.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "BK",
        control_id: 0x011E,
        row: 1,
        col_u: 13.0,
        width_u: 1.5,
    },
    TklKeySpec {
        label: "INS",
        control_id: 0x011F,
        row: 1,
        col_u: 15.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "HOM",
        control_id: 0x0120,
        row: 1,
        col_u: 16.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "PGU",
        control_id: 0x0121,
        row: 1,
        col_u: 17.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "TAB",
        control_id: 0x0122,
        row: 2,
        col_u: 0.0,
        width_u: 1.4,
    },
    TklKeySpec {
        label: "Q",
        control_id: 0x0123,
        row: 2,
        col_u: 1.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "W",
        control_id: 0x0124,
        row: 2,
        col_u: 2.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "E",
        control_id: 0x0125,
        row: 2,
        col_u: 3.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "R",
        control_id: 0x0126,
        row: 2,
        col_u: 4.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "T",
        control_id: 0x0127,
        row: 2,
        col_u: 5.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "Y",
        control_id: 0x0128,
        row: 2,
        col_u: 6.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "U",
        control_id: 0x0129,
        row: 2,
        col_u: 7.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "I",
        control_id: 0x012A,
        row: 2,
        col_u: 8.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "O",
        control_id: 0x012B,
        row: 2,
        col_u: 9.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "P",
        control_id: 0x012C,
        row: 2,
        col_u: 10.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "[",
        control_id: 0x012D,
        row: 2,
        col_u: 11.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "]",
        control_id: 0x012E,
        row: 2,
        col_u: 12.4,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "\\",
        control_id: 0x012F,
        row: 2,
        col_u: 13.4,
        width_u: 1.1,
    },
    TklKeySpec {
        label: "DEL",
        control_id: 0x0130,
        row: 2,
        col_u: 15.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "END",
        control_id: 0x0131,
        row: 2,
        col_u: 16.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "PGD",
        control_id: 0x0132,
        row: 2,
        col_u: 17.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "CAP",
        control_id: 0x0133,
        row: 3,
        col_u: 0.0,
        width_u: 1.7,
    },
    TklKeySpec {
        label: "A",
        control_id: 0x0134,
        row: 3,
        col_u: 1.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "S",
        control_id: 0x0135,
        row: 3,
        col_u: 2.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "D",
        control_id: 0x0136,
        row: 3,
        col_u: 3.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "F",
        control_id: 0x0137,
        row: 3,
        col_u: 4.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "G",
        control_id: 0x0138,
        row: 3,
        col_u: 5.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "H",
        control_id: 0x0139,
        row: 3,
        col_u: 6.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "J",
        control_id: 0x013A,
        row: 3,
        col_u: 7.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "K",
        control_id: 0x013B,
        row: 3,
        col_u: 8.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "L",
        control_id: 0x013C,
        row: 3,
        col_u: 9.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: ";",
        control_id: 0x013D,
        row: 3,
        col_u: 10.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "'",
        control_id: 0x013E,
        row: 3,
        col_u: 11.7,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "ENT",
        control_id: 0x013F,
        row: 3,
        col_u: 12.7,
        width_u: 1.8,
    },
    TklKeySpec {
        label: "SHF",
        control_id: 0x0140,
        row: 4,
        col_u: 0.0,
        width_u: 2.1,
    },
    TklKeySpec {
        label: "Z",
        control_id: 0x0141,
        row: 4,
        col_u: 2.1,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "X",
        control_id: 0x0142,
        row: 4,
        col_u: 3.1,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "C",
        control_id: 0x0143,
        row: 4,
        col_u: 4.1,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "V",
        control_id: 0x0144,
        row: 4,
        col_u: 5.1,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "B",
        control_id: 0x0145,
        row: 4,
        col_u: 6.1,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "N",
        control_id: 0x0146,
        row: 4,
        col_u: 7.1,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "M",
        control_id: 0x0147,
        row: 4,
        col_u: 8.1,
        width_u: 1.0,
    },
    TklKeySpec {
        label: ",",
        control_id: 0x0148,
        row: 4,
        col_u: 9.1,
        width_u: 1.0,
    },
    TklKeySpec {
        label: ".",
        control_id: 0x0149,
        row: 4,
        col_u: 10.1,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "/",
        control_id: 0x014A,
        row: 4,
        col_u: 11.1,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "SHF",
        control_id: 0x014B,
        row: 4,
        col_u: 12.1,
        width_u: 2.4,
    },
    TklKeySpec {
        label: "U",
        control_id: 0x014C,
        row: 4,
        col_u: 16.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "CTL",
        control_id: 0x014D,
        row: 5,
        col_u: 0.0,
        width_u: 1.25,
    },
    TklKeySpec {
        label: "WIN",
        control_id: 0x014E,
        row: 5,
        col_u: 1.25,
        width_u: 1.2,
    },
    TklKeySpec {
        label: "ALT",
        control_id: 0x014F,
        row: 5,
        col_u: 2.45,
        width_u: 1.25,
    },
    TklKeySpec {
        label: "SPACE",
        control_id: 0x0150,
        row: 5,
        col_u: 3.7,
        width_u: 5.9,
    },
    TklKeySpec {
        label: "ALT",
        control_id: 0x0151,
        row: 5,
        col_u: 9.6,
        width_u: 1.2,
    },
    TklKeySpec {
        label: "FN",
        control_id: 0x0152,
        row: 5,
        col_u: 10.8,
        width_u: 1.2,
    },
    TklKeySpec {
        label: "MNU",
        control_id: 0x0153,
        row: 5,
        col_u: 12.0,
        width_u: 1.2,
    },
    TklKeySpec {
        label: "CTL",
        control_id: 0x0154,
        row: 5,
        col_u: 13.2,
        width_u: 1.3,
    },
    TklKeySpec {
        label: "L",
        control_id: 0x0155,
        row: 5,
        col_u: 15.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "D",
        control_id: 0x0156,
        row: 5,
        col_u: 16.0,
        width_u: 1.0,
    },
    TklKeySpec {
        label: "R",
        control_id: 0x0157,
        row: 5,
        col_u: 17.0,
        width_u: 1.0,
    },
];

/// Returns the default index of the `W` key in [`TKL_KEYS`].
#[must_use]
pub fn default_tkl_key_index() -> usize {
    TKL_KEYS.iter().position(|k| k.label == "W").unwrap_or(0)
}

/// Maps a TKL schematic synthetic control ID (`0x0101..=0x0157`) to its USB HID Usage Page `0x07` code.
#[must_use]
pub const fn tkl_control_to_hid_usage(control_id: u16) -> Option<u8> {
    match control_id {
        0x0101 => Some(0x29),
        0x0102 => Some(0x3A),
        0x0103 => Some(0x3B),
        0x0104 => Some(0x3C),
        0x0105 => Some(0x3D),
        0x0106 => Some(0x3E),
        0x0107 => Some(0x3F),
        0x0108 => Some(0x40),
        0x0109 => Some(0x41),
        0x010A => Some(0x42),
        0x010B => Some(0x43),
        0x010C => Some(0x44),
        0x010D => Some(0x45),
        0x010E => Some(0x46),
        0x010F => Some(0x47),
        0x0110 => Some(0x48),
        0x0111 => Some(0x35),
        0x0112 => Some(0x1E),
        0x0113 => Some(0x1F),
        0x0114 => Some(0x20),
        0x0115 => Some(0x21),
        0x0116 => Some(0x22),
        0x0117 => Some(0x23),
        0x0118 => Some(0x24),
        0x0119 => Some(0x25),
        0x011A => Some(0x26),
        0x011B => Some(0x27),
        0x011C => Some(0x2D),
        0x011D => Some(0x2E),
        0x011E => Some(0x2A),
        0x011F => Some(0x49),
        0x0120 => Some(0x4A),
        0x0121 => Some(0x4B),
        0x0122 => Some(0x2B),
        0x0123 => Some(0x14),
        0x0124 => Some(0x1A),
        0x0125 => Some(0x08),
        0x0126 => Some(0x15),
        0x0127 => Some(0x17),
        0x0128 => Some(0x1C),
        0x0129 => Some(0x18),
        0x012A => Some(0x0C),
        0x012B => Some(0x12),
        0x012C => Some(0x13),
        0x012D => Some(0x2F),
        0x012E => Some(0x30),
        0x012F => Some(0x31),
        0x0130 => Some(0x4C),
        0x0131 => Some(0x4D),
        0x0132 => Some(0x4E),
        0x0133 => Some(0x39),
        0x0134 => Some(0x04),
        0x0135 => Some(0x16),
        0x0136 => Some(0x07),
        0x0137 => Some(0x09),
        0x0138 => Some(0x0A),
        0x0139 => Some(0x0B),
        0x013A => Some(0x0D),
        0x013B => Some(0x0E),
        0x013C => Some(0x0F),
        0x013D => Some(0x33),
        0x013E => Some(0x34),
        0x013F => Some(0x28),
        0x0140 => Some(0xE1),
        0x0141 => Some(0x1D),
        0x0142 => Some(0x1B),
        0x0143 => Some(0x06),
        0x0144 => Some(0x19),
        0x0145 => Some(0x05),
        0x0146 => Some(0x11),
        0x0147 => Some(0x10),
        0x0148 => Some(0x36),
        0x0149 => Some(0x37),
        0x014A => Some(0x38),
        0x014B => Some(0xE5),
        0x014C => Some(0x52),
        0x014D => Some(0xE0),
        0x014E => Some(0xE3),
        0x014F => Some(0xE2),
        0x0150 => Some(0x2C),
        0x0151 => Some(0xE6),
        0x0153 => Some(0x65),
        0x0154 => Some(0xE4),
        0x0155 => Some(0x50),
        0x0156 => Some(0x51),
        0x0157 => Some(0x4F),
        _ => None,
    }
}
