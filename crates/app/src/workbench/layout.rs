//! Workbench layout constants, interactive hit targets, and hardware schematic maps.

use domain::{AutoPowerOffTimeout, HeadsetEqPreset, LiftOffDistance, PerKeyPreset, PollingRate};
use win32_shell::ShellRect;

/// Logical 96-DPI default desktop window width (`SPEC.md` Section 2.1).
pub const DEFAULT_WINDOW_WIDTH: f32 = 1040.0;
/// Logical 96-DPI default desktop window height (`SPEC.md` Section 2.1).
pub const DEFAULT_WINDOW_HEIGHT: f32 = 680.0;
/// Logical width threshold below which the split pane collapses to a single column.
pub const STACK_BREAKPOINT_WIDTH: f32 = 860.0;
/// DPI/text scale threshold at or above which shell and split panes stack vertically.
pub const STACK_DPI_SCALE: f32 = 1.8;
/// Fixed left device rail logical width (`SPEC.md` Section 2.2).
pub const RAIL_WIDTH: f32 = 224.0;
/// Logical titlebar height (`SPEC.md` Section 2.1).
pub const TITLEBAR_HEIGHT: f32 = 40.0;
/// Logical System Tray popover width (`SPEC.md` Section 4).
pub const TRAY_POPOVER_WIDTH: f32 = 352.0;
/// Logical import modal maximum width (`SPEC.md` Section 5).
pub const IMPORT_MODAL_MAX_WIDTH: f32 = 680.0;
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
    /// Select a headset auto-power-off timeout (`0x1F20` v2+).
    SelectAutoPowerOff(AutoPowerOffTimeout),
    /// Select a clickable mouse schematic zone.
    SelectMouseZone(MouseZone),
    /// Cycle the onboard button action bound to the selected mouse zone.
    CycleMouseButtonAction,
    /// Select a clickable keycap inside the G915 X TKL schematic.
    SelectTklKey(usize),
    /// Select a LIGHTSYNC RGB lighting mode (`0=Solid, 1=Breathing, 2=ColorCycle, 3=Off`).
    SelectLightingMode(u8),
    /// Select a `0x8081` per-key RGB preset pill.
    SelectPerKeyPreset(PerKeyPreset),
    /// Select one of the 7 preset LIGHTSYNC color swatches.
    SelectLightingSwatch(usize),
    /// Interactive RGB brightness slider track (`0..=100`).
    BrightnessSlider {
        /// Horizontal slider track bounds.
        track: ShellRect,
    },
    /// Cycle the onboard binding for the currently selected keyboard key.
    CycleKeyAction,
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
