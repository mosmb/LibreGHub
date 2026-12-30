//! Zero-dependency CLI argument parser and command model for `libreghub-cli`.

use data::AudioBridgeTarget;
use domain::{
    AutoPowerOffTimeout, BatteryAlertConfig, ButtonAction, DpiStage, ExtendedLightingEffect,
    HeadsetEqPreset, KeyLedColor, LightingEffect, MacroStep, PerKeyPreset, PollingRate, RgbColor,
    SidetoneLevel, SmartShiftConfig, SmartShiftMode, WaveDirection, GAME_MODE_CAPS_LOCK,
    GAME_MODE_INSERT, GAME_MODE_NUM_LOCK, GAME_MODE_SCROLL_LOCK, GAME_MODE_WINDOWS,
};
use hidpp::codec::equalizer::EqGainPersistence;

/// Exit code for successful command execution.
pub const EXIT_OK: u8 = 0;
/// Exit code for device, protocol, ambiguity, or read-only runtime errors.
pub const EXIT_RUNTIME: u8 = 1;
/// Exit code for CLI usage or argument validation errors.
pub const EXIT_USAGE: u8 = 2;

/// Minimum allowed DPI for CLI validation.
pub const CLI_MIN_DPI: u16 = DpiStage::MIN_DPI;
/// Maximum allowed DPI for CLI validation.
pub const CLI_MAX_DPI: u16 = 32_000;
/// Minimum allowed 1-based onboard profile slot.
pub const CLI_MIN_PROFILE_SLOT: u8 = 1;
/// Maximum allowed 1-based onboard profile slot.
pub const CLI_MAX_PROFILE_SLOT: u8 = 5;
/// Default breathing effect period in milliseconds.
pub const DEFAULT_BREATHING_PERIOD_MS: u16 = 2_600;
/// Default color-cycle effect period in milliseconds.
pub const DEFAULT_CYCLE_PERIOD_MS: u16 = 5_000;
/// Minimum allowed RGB effect period in milliseconds.
pub const MIN_RGB_PERIOD_MS: u16 = 100;
/// Maximum allowed RGB effect period in milliseconds.
pub const MAX_RGB_PERIOD_MS: u16 = 60_000;
/// Default brightness percentage for active RGB effects when `--brightness` is omitted.
pub const DEFAULT_RGB_BRIGHTNESS: u8 = 100;
/// Default accent color for `set-keys` presets when `--accent` is omitted.
pub const DEFAULT_PER_KEY_ACCENT: RgbColor = RgbColor::new(0x38, 0xBD, 0xF8);
/// Default base color for `set-keys` presets when `--base` is omitted.
pub const DEFAULT_PER_KEY_BASE: RgbColor = RgbColor::new(0x10, 0x14, 0x20);

/// Lift-off distance (`LOD`) preset for `0x2202` optical sensors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LodLevel {
    /// Low lift-off distance (`1`).
    Low,
    /// Medium lift-off distance (`2`).
    Medium,
    /// High lift-off distance (`3`).
    High,
}

impl LodLevel {
    /// Parses a case-insensitive LOD label (`low`, `medium`, `high`).
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "low" => Ok(Self::Low),
            "medium" | "med" => Ok(Self::Medium),
            "high" => Ok(Self::High),
            other => Err(format!(
                "invalid --lod value '{other}' (expected: low, medium, or high)"
            )),
        }
    }

    /// Returns the `0x2202` wire byte (`1` Low, `2` Medium, `3` High).
    #[must_use]
    pub const fn as_wire_byte(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
        }
    }

    /// Returns the lowercase preset label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// Parsed CLI options combining global flags and the selected subcommand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliOptions {
    /// Use built-in simulated Logitech G trio instead of live USB HID hardware.
    pub mock: bool,
    /// Emit machine-readable JSON on stdout (including error envelopes).
    pub json: bool,
    /// Optional target device selector (id, name substring, kind, or 1-based index).
    pub device: Option<String>,
    /// Subcommand to execute.
    pub command: CliCommand,
}

/// Supported `libreghub-cli` subcommands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    /// Print CLI help text.
    Help,
    /// Print CLI version string.
    Version,
    /// List discovered peripherals and capabilities.
    List,
    /// Report battery percentage and charging state.
    Battery,
    /// Apply live sensor DPI (symmetric or `XxY`) with optional LOD preset.
    SetDpi {
        /// Horizontal DPI (`50..=32000`).
        dpi_x: u16,
        /// Vertical DPI (`50..=32000`).
        dpi_y: u16,
        /// Optional lift-off distance preset.
        lod: Option<LodLevel>,
    },
    /// Set report/polling rate in hertz.
    SetPolling {
        /// Validated polling rate.
        rate: PollingRate,
    },
    /// Switch active onboard profile slot (`1..=5`).
    SetProfile {
        /// 1-based onboard profile slot (`1..=5`).
        slot: u8,
    },
    /// Apply live RAM-only LIGHTSYNC RGB effect.
    SetRgb {
        /// Lighting effect mode and parameters.
        effect: LightingEffect,
        /// Optional brightness override (`0..=100`).
        brightness: Option<u8>,
        /// Optional zone/cluster ID override.
        zone: Option<u8>,
    },
    /// Apply extended RAM-only LIGHTSYNC RGB effect (`wave`, `starlight`, `ripple`, `screen-sampler`, `audio-viz`).
    SetExtendedRgb {
        /// Extended lighting effect mode and parameters.
        effect: ExtendedLightingEffect,
        /// Optional brightness override (`0..=100`).
        brightness: Option<u8>,
        /// Optional zone/cluster ID override.
        zone: Option<u8>,
    },
    /// List local software profiles.
    Profiles,
    /// Apply a local software profile to the target device.
    ApplyProfile {
        /// Software profile identifier.
        id: String,
    },
    /// Copy hardware-compatible settings from a local software profile to an onboard slot (`1..=5`).
    CopyToOnboard {
        /// Software profile identifier.
        id: String,
        /// 1-based target onboard slot (`1..=5`).
        slot: u8,
    },
    /// Set optical sensor angle snapping (`0x2230`).
    SetAngleSnapping {
        /// Enable or disable angle snapping.
        enabled: bool,
    },
    /// Set scroll wheel SmartShift mode and auto-disengage threshold (`0x2110`/`0x2111`).
    SetSmartShift {
        /// Validated SmartShift configuration.
        config: SmartShiftConfig,
    },
    /// Export an acoustic DSP preset for Equalizer APO, PipeWire, or CoreAudio AU.
    ExportApo {
        /// Built-in preset name (`broadcaster`, `studio_warm`, `radio`, `fps_footsteps`, `bass_boost`, `flat`).
        preset: String,
        /// Destination file path.
        out: String,
        /// Target OS audio bridge format.
        target: AudioBridgeTarget,
    },
    /// Report conservative battery runtime estimate in hours.
    BatteryEstimate,
    /// Set headset microphone sidetone percentage (`0..=100`).
    SetSidetone {
        /// Validated sidetone level.
        level: SidetoneLevel,
    },
    /// Apply live RAM-only per-key RGB lighting (`0x8081`).
    SetKeys {
        /// Optional built-in layout preset.
        preset: Option<PerKeyPreset>,
        /// Optional base color applied to non-highlighted matrix keys.
        base: Option<RgbColor>,
        /// Optional accent color applied to preset-highlighted keys.
        accent: Option<RgbColor>,
        /// Optional brightness override (`0..=100`).
        brightness: Option<u8>,
        /// Explicit `KEY=#RRGGBB` overrides applied on top of preset/base.
        overrides: Vec<KeyLedColor>,
        /// Optional saved custom theme name to load from `per_key_themes.json`.
        theme: Option<String>,
        /// Optional custom theme name to save the resolved frame under.
        save_theme: Option<String>,
    },
    /// List saved custom per-key RGB themes from `per_key_themes.json`.
    ListThemes,
    /// Bind an onboard mouse/keyboard button or control (`0x8100` / `0x1B04`).
    SetButton {
        /// Target control ID or 0-based button slot index.
        control_id: u16,
        /// Validated action to assign.
        action: ButtonAction,
        /// Optional inline macro steps written to an onboard macro sector (`macro_format_id == 1`).
        macro_steps: Option<Vec<MacroStep>>,
        /// Optional explicit macro sector index.
        macro_sector: Option<u16>,
    },
    /// Configure keyboard Game Mode key disabling (`0x4521` / `0x4522`).
    SetGameMode {
        /// Fixed `0x4521` disable bitmask bits selected by named flags.
        disabled_mask: u8,
        /// USB HID usages selected for `0x4522` disabling.
        disabled_usages: Vec<u8>,
        /// Re-enable all disabled keys when `true`.
        enable_all: bool,
    },
    /// Set keyboard Fn-key inversion (`0x40A0` / `0x40A2` / `0x40A3`).
    SetFnInversion {
        /// Desired Fn-key inversion state.
        inverted: bool,
        /// Optional target host slot for `0x40A3`.
        host: Option<u8>,
    },
    /// Read keyboard Fn-key inversion state (`0x40A0` / `0x40A2` / `0x40A3`).
    GetFnInversion {
        /// Optional target host slot for `0x40A3`.
        host: Option<u8>,
    },
    /// Read hardware headset equalizer capabilities and active band gains (`0x8310`).
    GetEq,
    /// Apply hardware headset equalizer preset or per-band signed dB gains (`0x8310`).
    SetEq {
        /// Optional built-in EQ preset.
        preset: Option<HeadsetEqPreset>,
        /// Optional explicit signed dB gains ordered from lowest to highest frequency.
        gains_db: Option<Vec<i8>>,
        /// Target persistence mode (`ram`, `both`, or `eeprom`).
        persistence: EqGainPersistence,
    },
    /// Set headset auto-power-off inactivity timeout (`0x1F20` v2+).
    SetAutoOff {
        /// Timeout in minutes (`0` / `never` disables auto-power-off).
        timeout: AutoPowerOffTimeout,
    },
    /// List stored pre-write onboard profile backups.
    Backups,
    /// Restore the latest validated onboard profile backup (taking a pre-restore safety backup).
    RestoreBackup {
        /// Optional 1-based onboard slot filter (`1..=5`).
        slot: Option<u8>,
    },
    /// Export the active onboard profile to a portable JSON file (`libreghub-profile-v1`).
    ExportProfile {
        /// Destination JSON file path.
        path: String,
    },
    /// Import a portable JSON profile envelope (taking a pre-import safety backup before write).
    ImportProfile {
        /// Source JSON file path.
        path: String,
    },
    /// Synchronize LIGHTSYNC RGB across all writable RGB peripherals (0 TX on read-only).
    SyncRgb {
        /// Target lighting effect.
        effect: LightingEffect,
        /// Optional brightness override (`0..=100`).
        brightness: Option<u8>,
    },
    /// Configure local low-battery alert threshold (`off` or `5..=50`).
    SetBatteryAlert {
        /// Validated low-battery alert configuration.
        config: BatteryAlertConfig,
    },
    /// Run a single headless automation pass (`daemon --once`).
    DaemonOnce,
    /// Manually check GitHub Releases for a newer version (strict opt-in; never runs automatically).
    CheckUpdate,
}

/// Structured error returned by argument parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliParseError {
    /// Human-readable validation or usage error message.
    pub message: String,
    /// Whether `--json` was present anywhere in argv.
    pub json: bool,
}

/// Returns the `--help` text for `libreghub-cli`.
#[must_use]
pub fn help_text() -> String {
    format!(
        "\
libreghub-cli v{} — scriptable Logitech G HID++ 2.0 CLI

USAGE:
  libreghub-cli [GLOBAL FLAGS] <COMMAND> [ARGS]

GLOBAL FLAGS:
  --mock               Use built-in simulated Logitech G trio (no USB hardware)
  --json               Emit machine-readable JSON on stdout (including errors)
  --device <selector>  Select device by exact id, name substring, kind, or 1-based index
  -h, --help           Show this help message
  -V, --version        Show version information

COMMANDS:
  list                                  List discovered devices and capabilities
  battery                               Report battery percentage and charging state
  set-dpi <dpi|XxY> [--lod low|medium|high]
                                        Set live sensor DPI ({CLI_MIN_DPI}..={CLI_MAX_DPI})
  set-polling <hz>                      Set polling rate (125|250|500|1000|2000|4000|8000)
  set-profile <slot>                    Switch active onboard profile slot ({CLI_MIN_PROFILE_SLOT}..={CLI_MAX_PROFILE_SLOT})
  set-rgb <effect> [options]            Apply live RAM-only LIGHTSYNC RGB effect:
                                          off
                                          static <#RRGGBB|RRGGBB>  (or shorthand <#RRGGBB>)
                                          breathing <#RRGGBB> [--period <ms>]
                                          cycle [--period <ms>]
                                        Options: --brightness <0..=100> --zone <u8>
  set-sidetone <0..=100>                Set headset microphone sidetone percentage
  set-keys [options] [KEY=#RRGGBB ...]  Apply live RAM-only per-key RGB (0x8081):
                                        Options: --preset <off|fps|moba|arrows>
                                                 --theme <name> --save-theme <name>
                                                 --base <#RRGGBB> --accent <#RRGGBB>
                                                 --brightness <0..=100>
                                        Groups: WASD, ZQSD, ARROWS, FKEYS, MODIFIERS
  list-themes (or themes)               List saved custom per-key RGB themes
  set-button <index|cid> <action> [--macro <steps>] [--sector <n>]
                                        Bind button/key (default, disabled, mouse:1..5,
                                        dpi-cycle, dpi-shift, dpi-up, dpi-down, profile-cycle,
                                        media:play|mute|vol-up|vol-down|next|prev,
                                        key:<mods>+<key>, macro:<page>:<offset>)
  set-gamemode (--disable <list> | --enable-all)
                                        Disable Game Mode keys (win,menu,caps,insert,scroll,num,tab,0xE3)
  set-fn-inversion <on|off> [--host n]  Toggle F1-F12 vs media inversion (0x40A0..0x40A3)
  get-fn-inversion [--host n]           Read F1-F12 vs media inversion state (0x40A0..0x40A3)
  get-eq                                Read hardware headset EQ capabilities, RAM, and EEPROM gains (0x8310)
  set-eq (--preset <p> | <b0,b1,...>) [--persistence <ram|both|eeprom>]
                                        Set hardware headset EQ (0x8310):
                                        Presets: flat, bass, fps, voice
                                        Gains:   comma-separated signed dB (e.g. -2,0,2,4,2)
                                                 or --gains <b0,b1,...>
                                        Mode:    both (default, adaptive 0x01), ram (0x00), eeprom (0x02)
  set-auto-off <0..=255|never>          Set headset auto-power-off timeout (0x1F20 v2+)
  backups                               List stored onboard profile backups
  restore-backup [--slot <1..=5>]       Restore latest validated onboard backup safely
  export-profile <path>                 Export active onboard profile to portable JSON
  import-profile <path>                 Import portable JSON profile safely (with backup)
  sync-rgb <color|off> [options]        Sync LIGHTSYNC RGB across all writable RGB devices:
                                        Options: --mode <solid|breathing|cycle|off>
                                                 --brightness <0..=100> --period <ms>
  set-battery-alert <off|5..=50>        Configure low-battery alert threshold
  profiles                              List local software profiles
  apply-profile <id>                    Apply a local software profile (RAM/live)
  copy-to-onboard <id> <slot>           Copy software profile to onboard slot (backup + verify)
  set-angle-snapping <on|off>           Toggle optical sensor angle snapping (0x2230)
  set-smartshift <ratchet|freespin> [--threshold <1..=255>]
                                        Configure SmartShift wheel mode (0x2110/0x2111)
  export-apo <preset> --out <path> [--target apo|pipewire|coreaudio]
                                        Export acoustic DSP preset to open audio bridge
  battery-estimate                      Estimate remaining battery runtime in hours
  daemon --once                         Run one headless automation pass (auto-switch + battery)
  check-update                          Manually check GitHub Releases (opt-in, no background calls)

EXIT CODES:
  0  Success
  1  Device, protocol, ambiguity, or read-only runtime error
  2  Usage or argument validation error
",
        env!("CARGO_PKG_VERSION")
    )
}

/// Returns the `--version` text for `libreghub-cli`.
#[must_use]
pub fn version_text() -> String {
    format!("libreghub-cli {}\n", env!("CARGO_PKG_VERSION"))
}

/// Parses raw CLI arguments (excluding `argv[0]`).
pub fn parse_args<S: AsRef<str>>(args: &[S]) -> Result<CliOptions, CliParseError> {
    let raw: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
    let json_hint = raw.contains(&"--json");
    let err = |message: String| CliParseError {
        message,
        json: json_hint,
    };

    if raw.is_empty() {
        return Err(err(
            "missing command (run `libreghub-cli --help` for usage)".to_string(),
        ));
    }

    let mut mock = false;
    let mut json = false;
    let mut device: Option<String> = None;
    let mut show_help = false;
    let mut show_version = false;

    let mut lod: Option<LodLevel> = None;
    let mut period_ms: Option<u16> = None;
    let mut brightness: Option<u8> = None;
    let mut zone: Option<u8> = None;
    let mut preset_raw: Option<&str> = None;
    let mut gains_raw: Option<&str> = None;
    let mut persistence_raw: Option<&str> = None;
    let mut slot_flag: Option<u8> = None;
    let mut base: Option<RgbColor> = None;
    let mut accent: Option<RgbColor> = None;
    let mut theme_name: Option<String> = None;
    let mut save_theme_name: Option<String> = None;
    let mut macro_raw: Option<&str> = None;
    let mut sector_flag: Option<u16> = None;
    let mut disable_raw: Option<&str> = None;
    let mut enable_all = false;
    let mut host_flag: Option<u8> = None;
    let mut mode_raw: Option<&str> = None;
    let mut once_flag = false;
    let mut threshold_flag: Option<u8> = None;
    let mut out_flag: Option<String> = None;
    let mut target_flag: Option<&str> = None;
    let mut direction_flag: Option<&str> = None;
    let mut sky_color: Option<RgbColor> = None;
    let mut positionals: Vec<&str> = Vec::new();

    let mut idx = 0usize;
    let mut after_double_dash = false;
    while idx < raw.len() {
        let token = raw[idx];
        if after_double_dash {
            positionals.push(token);
            idx += 1;
            continue;
        }
        if token == "--" {
            after_double_dash = true;
            idx += 1;
            continue;
        }

        if token == "--mock" {
            mock = true;
        } else if token == "--json" {
            json = true;
        } else if token == "--help" || token == "-h" {
            show_help = true;
        } else if token == "--version" || token == "-V" {
            show_version = true;
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--device").map_err(err)? {
            let trimmed = val.trim();
            if trimmed.is_empty() {
                return Err(err("--device selector must not be empty".to_string()));
            }
            if device.is_some() {
                return Err(err("--device may only be specified once".to_string()));
            }
            device = Some(trimmed.to_string());
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--lod").map_err(err)? {
            if lod.is_some() {
                return Err(err("--lod may only be specified once".to_string()));
            }
            lod = Some(LodLevel::parse(val).map_err(err)?);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--period").map_err(err)? {
            if period_ms.is_some() {
                return Err(err("--period may only be specified once".to_string()));
            }
            let parsed = parse_period_ms(val).map_err(err)?;
            period_ms = Some(parsed);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--brightness").map_err(err)? {
            if brightness.is_some() {
                return Err(err("--brightness may only be specified once".to_string()));
            }
            let parsed = parse_percent(val, "--brightness").map_err(err)?;
            brightness = Some(parsed);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--zone").map_err(err)? {
            if zone.is_some() {
                return Err(err("--zone may only be specified once".to_string()));
            }
            let parsed = val
                .parse::<u8>()
                .map_err(|_| err(format!("invalid --zone value '{val}' (expected 0..=255)")))?;
            zone = Some(parsed);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--preset").map_err(err)? {
            if preset_raw.is_some() {
                return Err(err("--preset may only be specified once".to_string()));
            }
            preset_raw = Some(val);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--gains").map_err(err)? {
            if gains_raw.is_some() {
                return Err(err("--gains may only be specified once".to_string()));
            }
            gains_raw = Some(val);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--persistence").map_err(err)? {
            if persistence_raw.is_some() {
                return Err(err("--persistence may only be specified once".to_string()));
            }
            persistence_raw = Some(val);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--slot").map_err(err)? {
            if slot_flag.is_some() {
                return Err(err("--slot may only be specified once".to_string()));
            }
            slot_flag = Some(parse_profile_slot(val).map_err(err)?);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--base").map_err(err)? {
            if base.is_some() {
                return Err(err("--base may only be specified once".to_string()));
            }
            base = Some(RgbColor::parse_hex(val).map_err(|e| err(e.to_string()))?);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--accent").map_err(err)? {
            if accent.is_some() {
                return Err(err("--accent may only be specified once".to_string()));
            }
            accent = Some(RgbColor::parse_hex(val).map_err(|e| err(e.to_string()))?);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--theme").map_err(err)? {
            if theme_name.is_some() {
                return Err(err("--theme may only be specified once".to_string()));
            }
            if val.trim().is_empty() {
                return Err(err("--theme must not be empty".to_string()));
            }
            theme_name = Some(val.trim().to_string());
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--save-theme").map_err(err)? {
            if save_theme_name.is_some() {
                return Err(err("--save-theme may only be specified once".to_string()));
            }
            if val.trim().is_empty() {
                return Err(err("--save-theme must not be empty".to_string()));
            }
            save_theme_name = Some(val.trim().to_string());
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--macro").map_err(err)? {
            if macro_raw.is_some() {
                return Err(err("--macro may only be specified once".to_string()));
            }
            macro_raw = Some(val);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--sector").map_err(err)? {
            if sector_flag.is_some() {
                return Err(err("--sector may only be specified once".to_string()));
            }
            let parsed = val
                .parse::<u16>()
                .map_err(|_| err(format!("invalid --sector value '{val}'")))?;
            sector_flag = Some(parsed);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--disable").map_err(err)? {
            if disable_raw.is_some() {
                return Err(err("--disable may only be specified once".to_string()));
            }
            disable_raw = Some(val);
        } else if token == "--enable-all" {
            enable_all = true;
        } else if token == "--once" {
            once_flag = true;
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--mode").map_err(err)? {
            if mode_raw.is_some() {
                return Err(err("--mode may only be specified once".to_string()));
            }
            mode_raw = Some(val);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--host").map_err(err)? {
            if host_flag.is_some() {
                return Err(err("--host may only be specified once".to_string()));
            }
            let parsed = val
                .parse::<u8>()
                .map_err(|_| err(format!("invalid --host value '{val}' (expected 0..=255)")))?;
            host_flag = Some(parsed);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--threshold").map_err(err)? {
            if threshold_flag.is_some() {
                return Err(err("--threshold may only be specified once".to_string()));
            }
            let parsed = val.parse::<u8>().map_err(|_| {
                err(format!(
                    "invalid --threshold value '{val}' (expected 1..=255)"
                ))
            })?;
            if parsed == 0 {
                return Err(err("--threshold must be in 1..=255".to_string()));
            }
            threshold_flag = Some(parsed);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--out").map_err(err)? {
            if out_flag.is_some() {
                return Err(err("--out may only be specified once".to_string()));
            }
            if val.trim().is_empty() {
                return Err(err("--out path must not be empty".to_string()));
            }
            out_flag = Some(val.trim().to_string());
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--target").map_err(err)? {
            if target_flag.is_some() {
                return Err(err("--target may only be specified once".to_string()));
            }
            target_flag = Some(val);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--direction").map_err(err)? {
            if direction_flag.is_some() {
                return Err(err("--direction may only be specified once".to_string()));
            }
            direction_flag = Some(val);
        } else if let Some(val) = take_flag_value(&raw, &mut idx, "--sky").map_err(err)? {
            if sky_color.is_some() {
                return Err(err("--sky may only be specified once".to_string()));
            }
            sky_color = Some(RgbColor::parse_hex(val).map_err(|e| err(e.to_string()))?);
        } else if is_signed_gain_list(token) {
            positionals.push(token);
        } else if token.starts_with('-') {
            return Err(err(format!("unknown flag '{token}'")));
        } else {
            positionals.push(token);
        }
        idx += 1;
    }

    if show_help {
        return Ok(CliOptions {
            mock,
            json,
            device,
            command: CliCommand::Help,
        });
    }
    if show_version {
        return Ok(CliOptions {
            mock,
            json,
            device,
            command: CliCommand::Version,
        });
    }

    let Some(&subcmd) = positionals.first() else {
        return Err(err(
            "missing command (run `libreghub-cli --help` for usage)".to_string(),
        ));
    };
    let rest = &positionals[1..];

    let has_per_key_flags = preset_raw.is_some() || base.is_some() || accent.is_some();
    let has_lot_b_flags = gains_raw.is_some() || slot_flag.is_some();

    let flag_rules: &[(&str, bool, &[&str])] = &[
        ("--lod", lod.is_some(), &["set-dpi"]),
        ("--period", period_ms.is_some(), &["set-rgb", "sync-rgb"]),
        (
            "--brightness",
            brightness.is_some(),
            &["set-rgb", "set-keys", "sync-rgb"],
        ),
        ("--zone", zone.is_some(), &["set-rgb"]),
        ("--preset", preset_raw.is_some(), &["set-keys", "set-eq"]),
        ("--gains", gains_raw.is_some(), &["set-eq"]),
        ("--persistence", persistence_raw.is_some(), &["set-eq"]),
        ("--slot", slot_flag.is_some(), &["restore-backup"]),
        ("--base", base.is_some(), &["set-keys"]),
        ("--accent", accent.is_some(), &["set-keys"]),
        ("--theme", theme_name.is_some(), &["set-keys"]),
        ("--save-theme", save_theme_name.is_some(), &["set-keys"]),
        ("--macro", macro_raw.is_some(), &["set-button"]),
        ("--sector", sector_flag.is_some(), &["set-button"]),
        ("--disable", disable_raw.is_some(), &["set-gamemode"]),
        ("--enable-all", enable_all, &["set-gamemode"]),
        (
            "--host",
            host_flag.is_some(),
            &["set-fn-inversion", "get-fn-inversion"],
        ),
        ("--mode", mode_raw.is_some(), &["sync-rgb"]),
        ("--once", once_flag, &["daemon"]),
        ("--threshold", threshold_flag.is_some(), &["set-smartshift"]),
        ("--direction", direction_flag.is_some(), &["set-rgb"]),
        ("--sky", sky_color.is_some(), &["set-rgb"]),
        ("--out", out_flag.is_some(), &["export-apo"]),
        ("--target", target_flag.is_some(), &["export-apo"]),
    ];
    for &(flag, present, allowed) in flag_rules {
        if present && !allowed.contains(&subcmd) {
            return Err(err(format!("{flag} is not valid with `{subcmd}`")));
        }
    }

    let command = match subcmd {
        "list" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if !rest.is_empty() {
                return Err(err(format!("unexpected argument '{}' for `list`", rest[0])));
            }
            CliCommand::List
        }
        "battery" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `battery`",
                    rest[0]
                )));
            }
            CliCommand::Battery
        }
        "set-dpi" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                false,
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if rest.len() != 1 {
                return Err(err(
                    "usage: set-dpi <dpi|XxY> [--lod low|medium|high]".to_string()
                ));
            }
            let (dpi_x, dpi_y) = parse_dpi(rest[0]).map_err(err)?;
            CliCommand::SetDpi { dpi_x, dpi_y, lod }
        }
        "set-polling" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if rest.len() != 1 {
                return Err(err(
                    "usage: set-polling <125|250|500|1000|2000|4000|8000>".to_string()
                ));
            }
            let hz = rest[0].parse::<u16>().map_err(|_| {
                err(format!(
                    "invalid polling rate '{}' (expected 125, 250, 500, 1000, 2000, 4000, or 8000)",
                    rest[0]
                ))
            })?;
            let rate = PollingRate::from_hz(hz).map_err(|e| err(e.to_string()))?;
            CliCommand::SetPolling { rate }
        }
        "set-profile" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if rest.len() != 1 {
                return Err(err(format!(
                    "usage: set-profile <{CLI_MIN_PROFILE_SLOT}..={CLI_MAX_PROFILE_SLOT}>"
                )));
            }
            let slot = parse_profile_slot(rest[0]).map_err(err)?;
            CliCommand::SetProfile { slot }
        }
        "set-rgb" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            if lod.is_some() {
                return Err(err("--lod is only valid with `set-dpi`".to_string()));
            }
            if let Some(ext) =
                parse_extended_rgb_args(rest, period_ms, direction_flag, sky_color).map_err(err)?
            {
                CliCommand::SetExtendedRgb {
                    effect: ext,
                    brightness,
                    zone,
                }
            } else {
                if direction_flag.is_some() {
                    return Err(err(
                        "--direction is only valid with `set-rgb wave`".to_string()
                    ));
                }
                if sky_color.is_some() {
                    return Err(err(
                        "--sky is only valid with `set-rgb starlight`".to_string()
                    ));
                }
                let effect = parse_rgb_args(rest, period_ms).map_err(err)?;
                CliCommand::SetRgb {
                    effect,
                    brightness,
                    zone,
                }
            }
        }
        "profiles" => {
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `profiles`",
                    rest[0]
                )));
            }
            CliCommand::Profiles
        }
        "apply-profile" => {
            if rest.len() != 1 || rest[0].trim().is_empty() {
                return Err(err("usage: apply-profile <id>".to_string()));
            }
            CliCommand::ApplyProfile {
                id: rest[0].trim().to_string(),
            }
        }
        "copy-to-onboard" => {
            if rest.len() != 2 || rest[0].trim().is_empty() {
                return Err(err(format!(
                    "usage: copy-to-onboard <id> <{CLI_MIN_PROFILE_SLOT}..={CLI_MAX_PROFILE_SLOT}>"
                )));
            }
            let slot = parse_profile_slot(rest[1]).map_err(err)?;
            CliCommand::CopyToOnboard {
                id: rest[0].trim().to_string(),
                slot,
            }
        }
        "set-angle-snapping" => {
            if rest.len() != 1 {
                return Err(err("usage: set-angle-snapping <on|off>".to_string()));
            }
            let enabled = match rest[0].trim().to_ascii_lowercase().as_str() {
                "on" | "true" | "1" | "enable" => true,
                "off" | "false" | "0" | "disable" => false,
                other => {
                    return Err(err(format!(
                        "invalid angle snapping value '{other}' (expected on or off)"
                    )));
                }
            };
            CliCommand::SetAngleSnapping { enabled }
        }
        "set-smartshift" => {
            if rest.len() != 1 {
                return Err(err(
                    "usage: set-smartshift <ratchet|freespin> [--threshold <1..=255>]".to_string(),
                ));
            }
            let mode = SmartShiftMode::parse(rest[0]).map_err(|e| err(e.to_string()))?;
            let threshold = threshold_flag.unwrap_or(10);
            let config = SmartShiftConfig::new(mode, threshold).map_err(|e| err(e.to_string()))?;
            CliCommand::SetSmartShift { config }
        }
        "export-apo" => {
            if rest.len() != 1 || rest[0].trim().is_empty() {
                return Err(err(
                    "usage: export-apo <preset> --out <path> [--target apo|pipewire|coreaudio]"
                        .to_string(),
                ));
            }
            let Some(out) = out_flag else {
                return Err(err("`export-apo` requires --out <path>".to_string()));
            };
            let target = match target_flag
                .unwrap_or("apo")
                .trim()
                .to_ascii_lowercase()
                .as_str()
            {
                "apo" | "equalizer-apo" | "equalizer_apo" => AudioBridgeTarget::EqualizerApo,
                "pipewire" | "pw" => AudioBridgeTarget::PipeWire,
                "coreaudio" | "core-audio" | "au" => AudioBridgeTarget::CoreAudioAu,
                other => {
                    return Err(err(format!(
                        "invalid --target '{other}' (expected apo, pipewire, or coreaudio)"
                    )));
                }
            };
            CliCommand::ExportApo {
                preset: rest[0].trim().to_string(),
                out,
                target,
            }
        }
        "battery-estimate" => {
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `battery-estimate`",
                    rest[0]
                )));
            }
            CliCommand::BatteryEstimate
        }
        "set-sidetone" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if rest.len() != 1 {
                return Err(err("usage: set-sidetone <0..=100>".to_string()));
            }
            let pct = parse_percent(rest[0], "sidetone").map_err(err)?;
            let level = SidetoneLevel::new(pct).map_err(|e| err(e.to_string()))?;
            CliCommand::SetSidetone { level }
        }
        "set-keys" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                false,
                zone.is_some(),
            )
            .map_err(err)?;
            let preset = match preset_raw {
                Some(raw_p) => {
                    Some(PerKeyPreset::parse_slug(raw_p).map_err(|e| err(e.to_string()))?)
                }
                None => None,
            };
            let overrides = parse_key_overrides(rest).map_err(err)?;
            if theme_name.is_some() && has_per_key_flags {
                return Err(err(
                    "--theme cannot be combined with --preset, --base, or --accent".to_string(),
                ));
            }
            if preset.is_none() && overrides.is_empty() && theme_name.is_none() {
                return Err(err(
                    "usage: set-keys [--preset off|fps|moba|arrows] [--theme <name>] [--save-theme <name>] [--base <#RRGGBB>] [--accent <#RRGGBB>] [--brightness <0..=100>] [KEY=#RRGGBB ...]".to_string(),
                ));
            }
            if macro_raw.is_some()
                || sector_flag.is_some()
                || disable_raw.is_some()
                || enable_all
                || host_flag.is_some()
            {
                return Err(err("unexpected flag for `set-keys`".to_string()));
            }
            CliCommand::SetKeys {
                preset,
                base,
                accent,
                brightness,
                overrides,
                theme: theme_name,
                save_theme: save_theme_name,
            }
        }
        "list-themes" | "themes" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `{subcmd}`",
                    rest[0]
                )));
            }
            CliCommand::ListThemes
        }
        "set-button" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if theme_name.is_some()
                || save_theme_name.is_some()
                || disable_raw.is_some()
                || enable_all
                || host_flag.is_some()
            {
                return Err(err("unexpected flag for `set-button`".to_string()));
            }
            if rest.len() != 2 {
                return Err(err(
                    "usage: set-button <index|cid> <action> [--macro \"key:0x04,delay:50,key-up:0x04\"] [--sector <n>]"
                        .to_string(),
                ));
            }
            let control_id = parse_control_target(rest[0]).map_err(err)?;
            let action = parse_button_action(rest[1]).map_err(err)?;
            let macro_steps = match macro_raw {
                Some(raw_steps) => Some(parse_macro_steps(raw_steps).map_err(err)?),
                None => None,
            };
            CliCommand::SetButton {
                control_id,
                action,
                macro_steps,
                macro_sector: sector_flag,
            }
        }
        "set-gamemode" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if theme_name.is_some()
                || save_theme_name.is_some()
                || macro_raw.is_some()
                || sector_flag.is_some()
                || host_flag.is_some()
            {
                return Err(err("unexpected flag for `set-gamemode`".to_string()));
            }
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `set-gamemode`",
                    rest[0]
                )));
            }
            if enable_all && disable_raw.is_some() {
                return Err(err(
                    "specify either `--disable <keys>` or `--enable-all`, not both".to_string(),
                ));
            }
            if enable_all {
                CliCommand::SetGameMode {
                    disabled_mask: 0,
                    disabled_usages: Vec::new(),
                    enable_all: true,
                }
            } else if let Some(list) = disable_raw {
                let (disabled_mask, disabled_usages) =
                    parse_game_mode_disable_list(list).map_err(err)?;
                CliCommand::SetGameMode {
                    disabled_mask,
                    disabled_usages,
                    enable_all: false,
                }
            } else {
                return Err(err(
                    "usage: set-gamemode (--disable <win,menu,caps,insert,scroll,num,tab|0xE3,...> | --enable-all)"
                        .to_string(),
                ));
            }
        }
        "set-fn-inversion" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if theme_name.is_some()
                || save_theme_name.is_some()
                || macro_raw.is_some()
                || sector_flag.is_some()
                || disable_raw.is_some()
                || enable_all
            {
                return Err(err("unexpected flag for `set-fn-inversion`".to_string()));
            }
            if rest.len() != 1 {
                return Err(err(
                    "usage: set-fn-inversion <on|off> [--host <0..=255>]".to_string()
                ));
            }
            let inverted = match rest[0].to_ascii_lowercase().as_str() {
                "on" | "true" | "1" => true,
                "off" | "false" | "0" => false,
                other => {
                    return Err(err(format!(
                        "invalid Fn inversion value '{other}' (expected on or off)"
                    )));
                }
            };
            CliCommand::SetFnInversion {
                inverted,
                host: host_flag,
            }
        }
        "get-fn-inversion" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if theme_name.is_some()
                || save_theme_name.is_some()
                || macro_raw.is_some()
                || sector_flag.is_some()
                || disable_raw.is_some()
                || enable_all
            {
                return Err(err("unexpected flag for `get-fn-inversion`".to_string()));
            }
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `get-fn-inversion`",
                    rest[0]
                )));
            }
            CliCommand::GetFnInversion { host: host_flag }
        }
        "get-eq" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `get-eq`",
                    rest[0]
                )));
            }
            CliCommand::GetEq
        }
        "set-eq" => {
            if slot_flag.is_some() {
                return Err(err("--slot is only valid with `restore-backup`".to_string()));
            }
            if base.is_some() || accent.is_some() {
                return Err(err(
                    "--base and --accent are only valid with `set-keys`".to_string()
                ));
            }
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            let has_gains_arg = gains_raw.is_some() || !rest.is_empty();
            if preset_raw.is_some() && has_gains_arg {
                return Err(err(
                    "specify either `--preset <name>` or explicit gains `<b0,b1,...>`, not both"
                        .to_string(),
                ));
            }
            let persistence = match persistence_raw {
                Some(raw_mode) => {
                    EqGainPersistence::parse(raw_mode).map_err(|e| err(e.to_string()))?
                }
                None => EqGainPersistence::VolatileAndNonVolatile,
            };
            if let Some(raw_p) = preset_raw {
                let preset = HeadsetEqPreset::parse(raw_p).map_err(|e| err(e.to_string()))?;
                CliCommand::SetEq {
                    preset: Some(preset),
                    gains_db: None,
                    persistence,
                }
            } else {
                let raw_list = match (gains_raw, rest) {
                    (Some(g), []) => g,
                    (None, [single]) => *single,
                    _ => {
                        return Err(err(
                            "usage: set-eq (--preset flat|bass|fps|voice | --gains <b0,b1,...> | <b0,b1,...>) [--persistence ram|both|eeprom]"
                                .to_string(),
                        ));
                    }
                };
                let gains_db = parse_eq_gains(raw_list).map_err(err)?;
                CliCommand::SetEq {
                    preset: None,
                    gains_db: Some(gains_db),
                    persistence,
                }
            }
        }
        "set-auto-off" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if rest.len() != 1 {
                return Err(err("usage: set-auto-off <0..=255|never>".to_string()));
            }
            let timeout = parse_auto_off(rest[0]).map_err(err)?;
            CliCommand::SetAutoOff { timeout }
        }
        "sync-rgb" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            if lod.is_some() || zone.is_some() || once_flag {
                return Err(err(
                    "--lod, --zone, and --once are not valid with `sync-rgb`".to_string(),
                ));
            }
            let effect = parse_sync_rgb_args(rest, mode_raw, period_ms).map_err(err)?;
            CliCommand::SyncRgb { effect, brightness }
        }
        "set-battery-alert" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if rest.len() != 1 {
                return Err(err(format!(
                    "usage: set-battery-alert <off|{}..={}>",
                    BatteryAlertConfig::MIN_THRESHOLD_PERCENT,
                    BatteryAlertConfig::MAX_THRESHOLD_PERCENT
                )));
            }
            let config = parse_battery_alert_arg(rest[0]).map_err(err)?;
            CliCommand::SetBatteryAlert { config }
        }
        "daemon" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if mode_raw.is_some() {
                return Err(err("--mode is not valid with `daemon`".to_string()));
            }
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `daemon`",
                    rest[0]
                )));
            }
            if !once_flag {
                return Err(err(
                    "usage: daemon --once [--mock] [--json] (use `libreghub --daemon` for persistent daemon mode)".to_string(),
                ));
            }
            CliCommand::DaemonOnce
        }
        "check-update" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if device.is_some() {
                return Err(err("--device is not valid with `check-update`".to_string()));
            }
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `check-update`",
                    rest[0]
                )));
            }
            CliCommand::CheckUpdate
        }
        "backups" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `backups`",
                    rest[0]
                )));
            }
            CliCommand::Backups
        }
        "restore-backup" => {
            if gains_raw.is_some() {
                return Err(err("--gains is only valid with `set-eq`".to_string()));
            }
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if !rest.is_empty() {
                return Err(err(format!(
                    "unexpected argument '{}' for `restore-backup`",
                    rest[0]
                )));
            }
            CliCommand::RestoreBackup { slot: slot_flag }
        }
        "export-profile" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if rest.len() != 1 || rest[0].trim().is_empty() {
                return Err(err("usage: export-profile <path>".to_string()));
            }
            CliCommand::ExportProfile {
                path: rest[0].to_string(),
            }
        }
        "import-profile" => {
            reject_lot_b_flags(subcmd, has_lot_b_flags).map_err(err)?;
            reject_per_key_flags(subcmd, has_per_key_flags).map_err(err)?;
            reject_unexpected_flags(
                subcmd,
                lod.is_some(),
                period_ms.is_some(),
                brightness.is_some(),
                zone.is_some(),
            )
            .map_err(err)?;
            if rest.len() != 1 || rest[0].trim().is_empty() {
                return Err(err("usage: import-profile <path>".to_string()));
            }
            CliCommand::ImportProfile {
                path: rest[0].to_string(),
            }
        }
        other => {
            return Err(err(format!(
                "unknown command '{other}' (run `libreghub-cli --help` for usage)"
            )));
        }
    };

    Ok(CliOptions {
        mock,
        json,
        device,
        command,
    })
}

fn take_flag_value<'a>(
    raw: &[&'a str],
    idx: &mut usize,
    flag: &str,
) -> Result<Option<&'a str>, String> {
    let token = raw[*idx];
    if token == flag {
        let Some(&next) = raw.get(*idx + 1) else {
            return Err(format!("{flag} requires a value"));
        };
        *idx += 1;
        return Ok(Some(next));
    }
    if let Some(rest) = token.strip_prefix(flag) {
        if let Some(val) = rest.strip_prefix('=') {
            return Ok(Some(val));
        }
    }
    Ok(None)
}

fn reject_unexpected_flags(
    subcmd: &str,
    has_lod: bool,
    has_period: bool,
    has_brightness: bool,
    has_zone: bool,
) -> Result<(), String> {
    if has_lod {
        return Err(format!("--lod is not valid with `{subcmd}`"));
    }
    if has_period {
        return Err(format!("--period is not valid with `{subcmd}`"));
    }
    if has_brightness {
        return Err(format!("--brightness is not valid with `{subcmd}`"));
    }
    if has_zone {
        return Err(format!("--zone is not valid with `{subcmd}`"));
    }
    Ok(())
}

fn reject_per_key_flags(subcmd: &str, has_per_key_flags: bool) -> Result<(), String> {
    if has_per_key_flags {
        return Err(format!(
            "--preset, --base, and --accent are not valid with `{subcmd}`"
        ));
    }
    Ok(())
}

fn reject_lot_b_flags(subcmd: &str, has_lot_b_flags: bool) -> Result<(), String> {
    if has_lot_b_flags {
        return Err(format!("--gains and --slot are not valid with `{subcmd}`"));
    }
    Ok(())
}

fn is_signed_gain_list(token: &str) -> bool {
    let bytes = token.as_bytes();
    bytes.len() >= 2 && bytes[0] == b'-' && bytes[1].is_ascii_digit()
}

fn parse_profile_slot(raw: &str) -> Result<u8, String> {
    let slot = raw.parse::<u8>().map_err(|_| {
        format!(
            "invalid profile slot '{raw}' (expected {CLI_MIN_PROFILE_SLOT}..={CLI_MAX_PROFILE_SLOT})"
        )
    })?;
    if !(CLI_MIN_PROFILE_SLOT..=CLI_MAX_PROFILE_SLOT).contains(&slot) {
        return Err(format!(
            "profile slot {slot} outside allowed range {CLI_MIN_PROFILE_SLOT}..={CLI_MAX_PROFILE_SLOT}"
        ));
    }
    Ok(slot)
}

fn parse_eq_gains(raw: &str) -> Result<Vec<i8>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("EQ gains list must not be empty".to_string());
    }
    let mut gains = Vec::new();
    for part in trimmed.split(',') {
        let g = part.trim().parse::<i8>().map_err(|_| {
            format!("invalid EQ gain '{part}' (expected signed integer dB, e.g. -2,0,2,4,2)")
        })?;
        gains.push(g);
    }
    Ok(gains)
}

fn parse_auto_off(raw: &str) -> Result<AutoPowerOffTimeout, String> {
    let lower = raw.trim().to_ascii_lowercase();
    if matches!(lower.as_str(), "never" | "off" | "disable" | "disabled") {
        return Ok(AutoPowerOffTimeout::disabled());
    }
    let mins = lower
        .parse::<u8>()
        .map_err(|_| format!("invalid auto-off timeout '{raw}' (expected 0..=255 or 'never')"))?;
    Ok(AutoPowerOffTimeout::new(mins))
}

fn parse_key_overrides(tokens: &[&str]) -> Result<Vec<KeyLedColor>, String> {
    let mut entries = Vec::new();
    for &token in tokens {
        let Some((lhs, rhs)) = token.split_once('=') else {
            return Err(format!(
                "invalid key override '{token}' (expected KEY=#RRGGBB)"
            ));
        };
        if rhs.contains('=') {
            return Err(format!(
                "invalid key override '{token}' (expected single '=')"
            ));
        }
        let color = RgbColor::parse_hex(rhs).map_err(|e| e.to_string())?;
        let key_codes = domain::parse_key_selector(lhs).map_err(|e| e.to_string())?;
        for key_code in key_codes {
            entries.push(KeyLedColor::new(key_code, color).map_err(|e| e.to_string())?);
        }
    }
    Ok(entries)
}

fn parse_dpi(raw: &str) -> Result<(u16, u16), String> {
    let trimmed = raw.trim();
    if let Some((lx, ly)) = trimmed.split_once(['x', 'X']) {
        let x = parse_dpi_value(lx, "X")?;
        let y = parse_dpi_value(ly, "Y")?;
        Ok((x, y))
    } else {
        let v = parse_dpi_value(trimmed, "")?;
        Ok((v, v))
    }
}

fn parse_dpi_value(raw: &str, axis: &str) -> Result<u16, String> {
    let label = if axis.is_empty() {
        "DPI".to_string()
    } else {
        format!("DPI {axis}")
    };
    let val = raw.parse::<u16>().map_err(|_| {
        format!("invalid {label} value '{raw}' (expected integer {CLI_MIN_DPI}..={CLI_MAX_DPI})")
    })?;
    if !(CLI_MIN_DPI..=CLI_MAX_DPI).contains(&val) {
        return Err(format!(
            "{label} value {val} outside allowed range {CLI_MIN_DPI}..={CLI_MAX_DPI}"
        ));
    }
    Ok(val)
}

fn parse_percent(raw: &str, label: &str) -> Result<u8, String> {
    let val = raw
        .parse::<u8>()
        .map_err(|_| format!("invalid {label} value '{raw}' (expected integer 0..=100)"))?;
    if val > 100 {
        return Err(format!("{label} value {val} outside allowed range 0..=100"));
    }
    Ok(val)
}

fn parse_period_ms(raw: &str) -> Result<u16, String> {
    let val = raw.parse::<u16>().map_err(|_| {
        format!("invalid --period value '{raw}' (expected integer {MIN_RGB_PERIOD_MS}..={MAX_RGB_PERIOD_MS} ms)")
    })?;
    if !(MIN_RGB_PERIOD_MS..=MAX_RGB_PERIOD_MS).contains(&val) {
        return Err(format!(
            "--period value {val} ms outside allowed range {MIN_RGB_PERIOD_MS}..={MAX_RGB_PERIOD_MS} ms"
        ));
    }
    Ok(val)
}

fn parse_extended_rgb_args(
    rest: &[&str],
    period_ms: Option<u16>,
    direction_raw: Option<&str>,
    sky_color: Option<RgbColor>,
) -> Result<Option<ExtendedLightingEffect>, String> {
    let Some(&mode) = rest.first() else {
        return Ok(None);
    };
    match mode.to_ascii_lowercase().as_str() {
        "wave" => {
            if rest.len() != 1 {
                return Err(format!(
                    "unexpected argument '{}' for `set-rgb wave`",
                    rest[1]
                ));
            }
            if sky_color.is_some() {
                return Err("--sky is only valid with `set-rgb starlight`".to_string());
            }
            let direction = match direction_raw {
                Some(raw) => WaveDirection::parse(raw).map_err(|e| e.to_string())?,
                None => WaveDirection::LeftToRight,
            };
            let speed_ms = period_ms.unwrap_or(1_500);
            Ok(Some(ExtendedLightingEffect::Wave {
                direction,
                speed_ms,
            }))
        }
        "starlight" => {
            if rest.len() > 2 {
                return Err(format!(
                    "unexpected argument '{}' for `set-rgb starlight`",
                    rest[2]
                ));
            }
            if direction_raw.is_some() {
                return Err("--direction is only valid with `set-rgb wave`".to_string());
            }
            let color = match rest.get(1) {
                Some(hex) => RgbColor::parse_hex(hex).map_err(|e| e.to_string())?,
                None => RgbColor::new(0xFF, 0xFF, 0xFF),
            };
            let sky = sky_color.unwrap_or(RgbColor::new(0x00, 0x10, 0x30));
            let speed_ms = period_ms.unwrap_or(2_000);
            Ok(Some(ExtendedLightingEffect::Starlight {
                color,
                sky_color: sky,
                speed_ms,
            }))
        }
        "ripple" => {
            if rest.len() > 2 {
                return Err(format!(
                    "unexpected argument '{}' for `set-rgb ripple`",
                    rest[2]
                ));
            }
            if direction_raw.is_some() {
                return Err("--direction is only valid with `set-rgb wave`".to_string());
            }
            if sky_color.is_some() {
                return Err("--sky is only valid with `set-rgb starlight`".to_string());
            }
            let color = match rest.get(1) {
                Some(hex) => RgbColor::parse_hex(hex).map_err(|e| e.to_string())?,
                None => RgbColor::new(0x38, 0xBD, 0xF8),
            };
            let speed_ms = period_ms.unwrap_or(1_000);
            Ok(Some(ExtendedLightingEffect::Ripple { color, speed_ms }))
        }
        "screen-sampler" | "screen_sampler" => {
            if rest.len() != 1 {
                return Err(format!(
                    "unexpected argument '{}' for `set-rgb screen-sampler`",
                    rest[1]
                ));
            }
            if period_ms.is_some() || direction_raw.is_some() || sky_color.is_some() {
                return Err(
                    "--period, --direction, and --sky are not valid with `set-rgb screen-sampler`"
                        .to_string(),
                );
            }
            Ok(Some(ExtendedLightingEffect::ScreenSampler))
        }
        "audio-viz" | "audio-visualizer" | "audio_visualizer" => {
            if rest.len() != 1 {
                return Err(format!(
                    "unexpected argument '{}' for `set-rgb audio-viz`",
                    rest[1]
                ));
            }
            if period_ms.is_some() || direction_raw.is_some() || sky_color.is_some() {
                return Err(
                    "--period, --direction, and --sky are not valid with `set-rgb audio-viz`"
                        .to_string(),
                );
            }
            Ok(Some(ExtendedLightingEffect::AudioVisualizer))
        }
        _ => Ok(None),
    }
}

fn parse_rgb_args(rest: &[&str], period_ms: Option<u16>) -> Result<LightingEffect, String> {
    let Some(&mode) = rest.first() else {
        return Err(
            "usage: set-rgb <off | static <#RRGGBB> | breathing <#RRGGBB> [--period <ms>] | cycle [--period <ms>] | <#RRGGBB>>"
                .to_string(),
        );
    };
    let lower = mode.to_ascii_lowercase();
    match lower.as_str() {
        "off" => {
            if period_ms.is_some() {
                return Err("--period is only valid with `breathing` or `cycle`".to_string());
            }
            if rest.len() != 1 {
                return Err(format!(
                    "unexpected argument '{}' for `set-rgb off`",
                    rest[1]
                ));
            }
            Ok(LightingEffect::Off)
        }
        "static" => {
            if period_ms.is_some() {
                return Err("--period is only valid with `breathing` or `cycle`".to_string());
            }
            if rest.len() != 2 {
                return Err("usage: set-rgb static <#RRGGBB|RRGGBB>".to_string());
            }
            let color = RgbColor::parse_hex(rest[1]).map_err(|e| e.to_string())?;
            Ok(LightingEffect::Static { color })
        }
        "breathing" => {
            if rest.len() != 2 {
                return Err("usage: set-rgb breathing <#RRGGBB|RRGGBB> [--period <ms>]".to_string());
            }
            let color = RgbColor::parse_hex(rest[1]).map_err(|e| e.to_string())?;
            Ok(LightingEffect::Breathing {
                color,
                period_ms: period_ms.unwrap_or(DEFAULT_BREATHING_PERIOD_MS),
            })
        }
        "cycle" => {
            if rest.len() != 1 {
                return Err(format!(
                    "unexpected argument '{}' for `set-rgb cycle`",
                    rest[1]
                ));
            }
            Ok(LightingEffect::ColorCycle {
                period_ms: period_ms.unwrap_or(DEFAULT_CYCLE_PERIOD_MS),
            })
        }
        _ => {
            if period_ms.is_some() {
                return Err("--period is only valid with `breathing` or `cycle`".to_string());
            }
            if rest.len() == 1 {
                if let Ok(color) = RgbColor::parse_hex(mode) {
                    return Ok(LightingEffect::Static { color });
                }
            }
            Err(format!(
                "invalid RGB effect '{mode}' (expected: off, static, breathing, cycle, or #RRGGBB)"
            ))
        }
    }
}

fn parse_control_target(raw: &str) -> Result<u16, String> {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    match lower.as_str() {
        "lmb" | "left" => return Ok(0x0050),
        "rmb" | "right" => return Ok(0x0051),
        "mid" | "middle" => return Ok(0x0052),
        "g4" | "back" => return Ok(0x0053),
        "g5" | "forward" => return Ok(0x0056),
        "dpi" => return Ok(0x00FD),
        _ => {}
    }
    if let Some(hex) = lower.strip_prefix("0x") {
        return u16::from_str_radix(hex, 16).map_err(|_| format!("invalid control ID '{trimmed}'"));
    }
    trimmed
        .parse::<u16>()
        .map_err(|_| format!("invalid button index or CID '{trimmed}'"))
}

fn parse_button_action(raw: &str) -> Result<ButtonAction, String> {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "default" | "def" => Ok(ButtonAction::Default),
        "disabled" | "disable" | "none" | "off" => Ok(ButtonAction::Disabled),
        "dpi-cycle" => Ok(ButtonAction::DpiCycle),
        "dpi-shift" => Ok(ButtonAction::DpiShift),
        "dpi-up" => Ok(ButtonAction::DpiUp),
        "dpi-down" => Ok(ButtonAction::DpiDown),
        "profile-cycle" => Ok(ButtonAction::ProfileCycle),
        _ if lower.starts_with("mouse:") => {
            let btn = lower["mouse:".len()..]
                .parse::<u8>()
                .map_err(|_| format!("invalid mouse button action '{raw}' (expected mouse:1..5)"))?;
            if !(1..=5).contains(&btn) {
                return Err(format!("mouse button {btn} outside allowed range 1..=5"));
            }
            Ok(ButtonAction::MouseButton(btn))
        }
        _ if lower.starts_with("media:") => {
            let usage = match &lower["media:".len()..] {
                "play" | "play-pause" => 0x00CD,
                "mute" => 0x00E2,
                "vol-up" | "volume-up" => 0x00E9,
                "vol-down" | "volume-down" => 0x00EA,
                "next" => 0x00B5,
                "prev" | "previous" => 0x00B6,
                other => {
                    if let Some(hex) = other.strip_prefix("0x") {
                        u16::from_str_radix(hex, 16)
                            .map_err(|_| format!("invalid media usage '{other}'"))?
                    } else {
                        return Err(format!(
                            "unknown media action '{other}' (expected play, mute, vol-up, vol-down, next, prev, or 0xNNNN)"
                        ));
                    }
                }
            };
            Ok(ButtonAction::ConsumerControl(usage))
        }
        _ if lower.starts_with("key:") => parse_key_combo_action(&lower["key:".len()..]),
        _ if lower.starts_with("macro:") => {
            let rest = &lower["macro:".len()..];
            let Some((page_raw, offset_raw)) = rest.split_once(':') else {
                return Err(format!(
                    "invalid macro action '{raw}' (expected macro:<page>:<offset>)"
                ));
            };
            let page = parse_u8_auto(page_raw)?;
            let offset = parse_u8_auto(offset_raw)?;
            Ok(ButtonAction::MacroRef(format!("page{page}:off{offset}")))
        }
        _ => Err(format!(
            "invalid button action '{raw}' (expected default, disabled, mouse:1..5, dpi-cycle, dpi-shift, dpi-up, dpi-down, profile-cycle, media:<...>, key:<mods>+<key>, or macro:<page>:<offset>)"
        )),
    }
}

fn parse_key_combo_action(spec: &str) -> Result<ButtonAction, String> {
    let parts: Vec<&str> = spec
        .split('+')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        return Err("key combo must not be empty".to_string());
    }
    let mut modifiers = 0u8;
    let key_part = parts[parts.len() - 1];
    for &mod_tok in &parts[..parts.len() - 1] {
        match mod_tok {
            "ctrl" | "control" => modifiers |= 0x01,
            "shift" => modifiers |= 0x02,
            "alt" => modifiers |= 0x04,
            "meta" | "win" | "super" | "cmd" | "gui" => modifiers |= 0x08,
            _ => {
                if let Ok(raw_mod) = parse_u8_auto(mod_tok) {
                    modifiers |= raw_mod;
                } else {
                    return Err(format!("unknown key modifier '{mod_tok}'"));
                }
            }
        }
    }
    let usage = if let Ok(code) = parse_u8_auto(key_part) {
        code
    } else {
        domain::parse_key_code(key_part).map_err(|e| e.to_string())?
    };
    Ok(ButtonAction::KeyCombo { modifiers, usage })
}

fn parse_macro_steps(raw: &str) -> Result<Vec<MacroStep>, String> {
    let mut steps = Vec::new();
    for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let Some((op, val)) = token.split_once(':') else {
            return Err(format!("invalid macro step '{token}' (expected op:value)"));
        };
        let step = match op.trim().to_ascii_lowercase().as_str() {
            "key" | "key-down" | "down" => MacroStep::KeyDown(parse_u8_auto(val.trim())?),
            "key-up" | "up" => MacroStep::KeyUp(parse_u8_auto(val.trim())?),
            "delay" | "wait" => {
                let ms = val
                    .trim()
                    .strip_suffix("ms")
                    .unwrap_or(val.trim())
                    .parse::<u16>()
                    .map_err(|_| format!("invalid macro delay '{val}'"))?;
                MacroStep::DelayMs(ms)
            }
            "mouse-down" => MacroStep::MouseDown(parse_u8_auto(val.trim())?),
            "mouse-up" => MacroStep::MouseUp(parse_u8_auto(val.trim())?),
            "consumer-down" => MacroStep::ConsumerDown(parse_u16_auto(val.trim())?),
            "consumer-up" => MacroStep::ConsumerUp(parse_u16_auto(val.trim())?),
            other => {
                return Err(format!(
                    "unknown macro step op '{other}' (expected key, key-up, delay, mouse-down, mouse-up, consumer-down, consumer-up)"
                ));
            }
        };
        steps.push(step);
    }
    if steps.is_empty() {
        return Err("inline --macro must contain at least one step".to_string());
    }
    Ok(steps)
}

fn parse_game_mode_disable_list(raw: &str) -> Result<(u8, Vec<u8>), String> {
    let mut mask = 0u8;
    let mut usages = Vec::new();
    for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        match token.to_ascii_lowercase().as_str() {
            "win" | "windows" | "super" | "meta" | "gui" => {
                mask |= GAME_MODE_WINDOWS;
                for u in [0xE3u8, 0xE7u8] {
                    if !usages.contains(&u) {
                        usages.push(u);
                    }
                }
            }
            "menu" | "app" | "application" => {
                if !usages.contains(&0x65) {
                    usages.push(0x65);
                }
            }
            "caps" | "capslock" => {
                mask |= GAME_MODE_CAPS_LOCK;
                if !usages.contains(&0x39) {
                    usages.push(0x39);
                }
            }
            "insert" | "ins" => {
                mask |= GAME_MODE_INSERT;
                if !usages.contains(&0x49) {
                    usages.push(0x49);
                }
            }
            "scroll" | "scrolllock" => {
                mask |= GAME_MODE_SCROLL_LOCK;
                if !usages.contains(&0x47) {
                    usages.push(0x47);
                }
            }
            "num" | "numlock" => {
                mask |= GAME_MODE_NUM_LOCK;
                if !usages.contains(&0x53) {
                    usages.push(0x53);
                }
            }
            "tab" | "alt+tab" => {
                if !usages.contains(&0x2B) {
                    usages.push(0x2B);
                }
            }
            _ => {
                let code = parse_u8_auto(token)?;
                if code == 0x00 {
                    return Err("Game Mode HID usage 0x00 is reserved".to_string());
                }
                if !usages.contains(&code) {
                    usages.push(code);
                }
            }
        }
    }
    if mask == 0 && usages.is_empty() {
        return Err("--disable list must not be empty".to_string());
    }
    Ok((mask, usages))
}

fn parse_u8_auto(raw: &str) -> Result<u8, String> {
    let trimmed = raw.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u8::from_str_radix(hex, 16).map_err(|_| format!("invalid hex byte '{trimmed}'"))
    } else {
        trimmed
            .parse::<u8>()
            .map_err(|_| format!("invalid byte value '{trimmed}'"))
    }
}

fn parse_u16_auto(raw: &str) -> Result<u16, String> {
    let trimmed = raw.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u16::from_str_radix(hex, 16).map_err(|_| format!("invalid hex u16 '{trimmed}'"))
    } else {
        trimmed
            .parse::<u16>()
            .map_err(|_| format!("invalid u16 value '{trimmed}'"))
    }
}

fn parse_sync_rgb_args(
    args: &[&str],
    mode_raw: Option<&str>,
    period_ms: Option<u16>,
) -> Result<LightingEffect, String> {
    let mode = mode_raw
        .map(|m| m.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if args.len() > 1 {
        return Err(
            "usage: sync-rgb <color|off> [--mode solid|breathing|cycle|off] [--brightness 0..=100]"
                .to_string(),
        );
    }
    let first = args.first().copied().map(str::trim);
    if mode == "off" || first.is_some_and(|s| s.eq_ignore_ascii_case("off")) {
        if period_ms.is_some() {
            return Err("--period is not valid with mode `off`".to_string());
        }
        if !mode.is_empty() && mode != "off" {
            return Err(format!("color 'off' conflicts with --mode '{mode}'"));
        }
        if mode == "off" && first.is_some_and(|s| !s.eq_ignore_ascii_case("off")) {
            return Err(format!(
                "unexpected argument '{}' for `sync-rgb --mode off`",
                first.unwrap_or_default()
            ));
        }
        return Ok(LightingEffect::Off);
    }
    if mode == "cycle" || first.is_some_and(|s| s.eq_ignore_ascii_case("cycle")) {
        if !mode.is_empty() && mode != "cycle" {
            return Err(format!("mode 'cycle' conflicts with --mode '{mode}'"));
        }
        if mode == "cycle" && first.is_some_and(|s| !s.eq_ignore_ascii_case("cycle")) {
            return Err(format!(
                "unexpected argument '{}' for `sync-rgb --mode cycle`",
                first.unwrap_or_default()
            ));
        }
        return Ok(LightingEffect::ColorCycle {
            period_ms: period_ms.unwrap_or(DEFAULT_CYCLE_PERIOD_MS),
        });
    }
    let Some(color_str) = first else {
        return Err(
            "usage: sync-rgb <color|off> [--mode solid|breathing|cycle|off] [--brightness 0..=100]"
                .to_string(),
        );
    };
    let color = RgbColor::parse_hex(color_str).map_err(|e| e.to_string())?;
    match mode.as_str() {
        "" | "solid" | "static" => {
            if period_ms.is_some() {
                return Err("--period is only valid with `breathing` or `cycle`".to_string());
            }
            Ok(LightingEffect::Static { color })
        }
        "breathing" => Ok(LightingEffect::Breathing {
            color,
            period_ms: period_ms.unwrap_or(DEFAULT_BREATHING_PERIOD_MS),
        }),
        other => Err(format!(
            "invalid --mode '{other}' (expected solid, breathing, cycle, or off)"
        )),
    }
}

fn parse_battery_alert_arg(raw: &str) -> Result<BatteryAlertConfig, String> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("off") || trimmed.eq_ignore_ascii_case("disable") {
        return Ok(BatteryAlertConfig::new(
            false,
            BatteryAlertConfig::DEFAULT_THRESHOLD_PERCENT,
        ));
    }
    let pct = trimmed.parse::<u8>().map_err(|_| {
        format!(
            "invalid battery alert threshold '{trimmed}' (expected off or {}..={})",
            BatteryAlertConfig::MIN_THRESHOLD_PERCENT,
            BatteryAlertConfig::MAX_THRESHOLD_PERCENT
        )
    })?;
    let cfg = BatteryAlertConfig {
        enabled: true,
        threshold_percent: pct,
    };
    cfg.validate().map_err(|e| e.to_string())?;
    Ok(cfg)
}
