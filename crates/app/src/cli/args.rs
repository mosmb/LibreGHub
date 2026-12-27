//! Zero-dependency CLI argument parser and command model for `libreghub-cli`.

use domain::{
    AutoPowerOffTimeout, DpiStage, HeadsetEqPreset, KeyLedColor, LightingEffect, PerKeyPreset,
    PollingRate, RgbColor, SidetoneLevel,
};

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
    },
    /// Read hardware headset equalizer capabilities and active band gains (`0x8310`).
    GetEq,
    /// Apply hardware headset equalizer preset or per-band signed dB gains (`0x8310`).
    SetEq {
        /// Optional built-in EQ preset.
        preset: Option<HeadsetEqPreset>,
        /// Optional explicit signed dB gains ordered from lowest to highest frequency.
        gains_db: Option<Vec<i8>>,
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
                                                 --base <#RRGGBB> --accent <#RRGGBB>
                                                 --brightness <0..=100>
                                        Groups: WASD, ZQSD, ARROWS, FKEYS, MODIFIERS
  get-eq                                Read hardware headset EQ bands and gains (0x8310)
  set-eq (--preset <p> | <b0,b1,...>)   Set hardware headset EQ (0x8310):
                                        Presets: flat, bass, fps, voice
                                        Gains:   comma-separated signed dB (e.g. -2,0,2,4,2)
                                                 or --gains <b0,b1,...>
  set-auto-off <0..=255|never>          Set headset auto-power-off timeout (0x1F20 v2+)
  backups                               List stored onboard profile backups
  restore-backup [--slot <1..=5>]       Restore latest validated onboard backup safely
  export-profile <path>                 Export active onboard profile to portable JSON
  import-profile <path>                 Import portable JSON profile safely (with backup)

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
    let mut slot_flag: Option<u8> = None;
    let mut base: Option<RgbColor> = None;
    let mut accent: Option<RgbColor> = None;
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
            let effect = parse_rgb_args(rest, period_ms).map_err(err)?;
            CliCommand::SetRgb {
                effect,
                brightness,
                zone,
            }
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
            if preset.is_none() && overrides.is_empty() {
                return Err(err(
                    "usage: set-keys [--preset off|fps|moba|arrows] [--base <#RRGGBB>] [--accent <#RRGGBB>] [--brightness <0..=100>] [KEY=#RRGGBB ...]".to_string(),
                ));
            }
            CliCommand::SetKeys {
                preset,
                base,
                accent,
                brightness,
                overrides,
            }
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
            if let Some(raw_p) = preset_raw {
                let preset = HeadsetEqPreset::parse(raw_p).map_err(|e| err(e.to_string()))?;
                CliCommand::SetEq {
                    preset: Some(preset),
                    gains_db: None,
                }
            } else {
                let raw_list = match (gains_raw, rest) {
                    (Some(g), []) => g,
                    (None, [single]) => *single,
                    _ => {
                        return Err(err(
                            "usage: set-eq (--preset flat|bass|fps|voice | --gains <b0,b1,...> | <b0,b1,...>)"
                                .to_string(),
                        ));
                    }
                };
                let gains_db = parse_eq_gains(raw_list).map_err(err)?;
                CliCommand::SetEq {
                    preset: None,
                    gains_db: Some(gains_db),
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
