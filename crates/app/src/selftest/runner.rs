//! End-to-end raw-wire self-validation suite across 34 Logitech G profiles and safety scenarios.

use std::fs;

use data::{
    export_profile_to_json, import_profile_from_json, validate_backup_for_restore,
    FileAutoSwitchStore, FilePerKeyThemeStore, InMemoryAutoSwitchStore, InMemoryBackupStore,
};
use domain::{
    AppProfileRule, AutoPowerOffTimeout, AutoSwitchConfig, AutoSwitchStore, ButtonAction,
    ButtonMapping, CustomPerKeyTheme, DeviceKind, DomainError, DpiStage, GameModeConfig,
    HeadsetEqConfig, HeadsetEqPreset, KeyLedColor, LiftOffDistance, LightingConfig, LightingEffect,
    MacroStep, OnboardBackupStore, OnboardProfile, PerKeyLightingFrame, PerKeyPreset, PollingRate,
    ProfileBackup, RgbColor, SidetoneLevel, UsbId, GAME_MODE_CAPS_LOCK, GAME_MODE_WINDOWS,
};
use hid_windows::{
    build_iokit_path, classify_usb_device, filter_and_deduplicate_iokit_devices,
    parse_hidpp_report_caps, parse_hidraw_uevent, parse_iokit_path, select_linux_hidraw_caps,
    HidReportCaps, MacOsDeviceProperties, RawWireFrame, VirtualHidBus, VirtualHidTransport,
    VirtualUsbDevice, WireChannel, DIRECT_DEVICE_INDEX,
};
use hidpp::codec::onboard_profiles::{to_lower_hex, verify_sector_crc, OnboardMode};
use hidpp::codec::per_key_lighting::{scale_color, FN_COMMIT, FN_SET_KEYS_BIG, FN_SET_KEYS_SMALL};
use hidpp::codec::root;
use hidpp::{DeviceSession, FeatureId, HidTransport, ReportId};
use win32_shell::linux_x11::{
    decode_event, encode_create_window, encode_setup_request, parse_display,
    parse_proc_status_vmrss_mb, try_take_packet, X11Event, X11Packet,
};
use win32_shell::login_startup::{
    is_valid_desktop_entry, is_valid_launch_agent_plist, render_desktop_entry,
    render_launch_agent_plist, xdg_autostart_desktop_path,
};
use win32_shell::tray_badge::{format_tray_tooltip, render_tray_icon_rgba};
use win32_shell::{ShellCallbacks, ShellEvent};

use crate::daemon::{DaemonHost, DaemonRunner};
use crate::selftest::profiles;
use crate::selftest::virtual_firmware::{
    VirtualDeviceFirmware, VirtualEqSpec, VirtualReceiverFirmware,
};
use crate::workbench::WorkbenchController;

/// Outcome of a single end-to-end raw-wire self-test scenario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfTestScenarioResult {
    /// Stable kebab-case scenario identifier.
    pub id: String,
    /// Human-readable scenario title.
    pub title: String,
    /// Whether every assertion in the scenario succeeded.
    pub passed: bool,
    /// Total raw wire frames received across the scenario.
    pub frames_exchanged: usize,
    /// Number of discrete assertions passed.
    pub checks_passed: usize,
    /// Short summary or failure detail.
    pub detail: String,
}

/// Aggregate result returned by [`run_wire_self_test`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfTestReport {
    /// Ordered results for all 34 self-test scenarios.
    pub scenarios: Vec<SelfTestScenarioResult>,
}

impl SelfTestReport {
    /// Returns `true` when every scenario passed.
    #[must_use]
    pub fn all_passed(&self) -> bool {
        !self.scenarios.is_empty() && self.scenarios.iter().all(|s| s.passed)
    }

    /// Returns the number of scenarios that passed.
    #[must_use]
    pub fn passed_count(&self) -> usize {
        self.scenarios.iter().filter(|s| s.passed).count()
    }

    /// Returns the total raw wire frames exchanged across all scenarios.
    #[must_use]
    pub fn total_frames_exchanged(&self) -> usize {
        self.scenarios.iter().map(|s| s.frames_exchanged).sum()
    }

    /// Returns the total number of checks passed across all scenarios.
    #[must_use]
    pub fn total_checks_passed(&self) -> usize {
        self.scenarios.iter().map(|s| s.checks_passed).sum()
    }
}

struct ScenarioCtx {
    frames: usize,
    checks: usize,
}

impl ScenarioCtx {
    fn new() -> Self {
        Self {
            frames: 0,
            checks: 0,
        }
    }

    fn count_frames<R: hid_windows::VirtualHidResponder>(
        &mut self,
        transport: &VirtualHidTransport<R>,
    ) {
        self.frames += transport
            .recorded_exchanges()
            .iter()
            .map(|ex| ex.rx_frames.len())
            .sum::<usize>();
    }

    fn check(&mut self, cond: bool, msg: &str) -> Result<(), String> {
        if cond {
            self.checks += 1;
            Ok(())
        } else {
            Err(msg.to_string())
        }
    }
}

type ScenarioFn = fn(&mut ScenarioCtx) -> Result<String, String>;

struct ProbeOutcome {
    found: Vec<(u8, hidpp::ProtocolVersion)>,
    rx: VirtualReceiverFirmware,
    sleeps: Vec<u32>,
    frames: usize,
}

/// Runs all 34 deterministic raw-wire virtual HID bus self-validation scenarios.
#[must_use]
pub fn run_wire_self_test() -> SelfTestReport {
    let entries: Vec<(&str, &str, ScenarioFn)> = vec![
        (
            "g-pro-x-superlight-wired-and-rx",
            "G PRO X Superlight (0xC547 slot 0x01, 0x1001, 0x2201, 0x8060, 0x8100 fmt 3)",
            scenario_g_pro_x_superlight,
        ),
        (
            "g-pro-x-superlight-2-8khz",
            "G PRO X Superlight 2 (0xC54D, 0x1004, 0x2202 ind Y + LOD, 0x8061 8 kHz)",
            scenario_g_pro_x_superlight_2,
        ),
        (
            "g502-hero-wired-8070",
            "G502 HERO wired (0xC08B, 0x2201, 0x8060, 0x8070 ColorLeds, 0x8100 fmt 3)",
            scenario_g502_hero_wired,
        ),
        (
            "g502-x-plus-host-mode-rgb",
            "G502 X PLUS (0xC547, 0x2202 dpiY=0, 0x8071 RGB, 0x8100 fmt 5 Host mode)",
            scenario_g502_x_plus_host_mode,
        ),
        (
            "g305-unwritten-sector-quirk",
            "G305 LIGHTSPEED (0xC53F, 0x1000, unwritten 0x8100 fallback)",
            scenario_g305_unwritten_sector,
        ),
        (
            "dual-c547-mouse-and-g915x-tkl",
            "Dual 0xC547 dongles (Superlight + G915 X TKL live 0x8071 zero flash)",
            scenario_dual_c547_mouse_and_g915x_tkl,
        ),
        (
            "multi-slot-c547-mouse-plus-g515",
            "Multi-slot 0xC547 (Superlight + G515 + offline 0x8F/0x09 zero sleeps)",
            scenario_multi_slot_c547_mouse_plus_g515,
        ),
        (
            "g915-tkl-408e",
            "G915 TKL (0xC545, 0x1001, 0x8071, 0x8100 fmt 4 fail-closed)",
            scenario_g915_tkl_408e,
        ),
        (
            "headsets-gprox-wireless-and-g733",
            "Headsets: G PRO X Wireless (0x0ABA) and G733 (0x0AB5, 0x8070 RGB)",
            scenario_headsets_gprox_and_g733,
        ),
        (
            "headset-gprox2-centurion-fail-closed",
            "G PRO X 2 Centurion-only (0x0AF7 fail-closed, 0 write frames)",
            scenario_headset_gprox2_centurion,
        ),
        (
            "chaos-sleep-wake-busy-and-broadcasts",
            "Chaos: unsolicited sw_id=0, sleep-wake 0x8F/0x09, busy 0xFF/0x08 backoff",
            scenario_chaos_fault_injection,
        ),
        (
            "safety-corrupt-crc-dfu-bolt-and-probe-ro",
            "Safety: corrupt CRC, forbidden feature IDs, Bolt 0xC548, full RO probe",
            scenario_safety_guards_and_ro_probe,
        ),
        (
            "lot-a-auto-switch-hotplug-and-tray-badge",
            "Lot A: auto-switch dedup/restore, RO block, store round-trip, tray badge",
            scenario_lot_a_auto_switch_and_tray_badge,
        ),
        (
            "lot-c-per-key-0x8081-and-cli",
            "Lot C: 0x8081 per-key RGB raw-wire, RO 0 TX, and libreghub-cli E2E",
            scenario_lot_c_per_key_0x8081_and_cli,
        ),
        (
            "lot-b-headset-eq-auto-off-hero2-and-backup-restore",
            "Lot B: 0x8310 EQ (5/10-band), 0x1F20 v2/v1 fail-closed, 0x2202 LOD+X/Y, backup restore, JSON, CLI",
            scenario_lot_b_headset_eq_auto_off_hero2_and_backup_restore,
        ),
        (
            "cross-platform-hid-descriptors-and-x11-protocol",
            "Cross-platform: HID report descriptor parser, sysfs uevent, IOKit dedup, X11 wire, startup plists/.desktop",
            scenario_cross_platform_hid_descriptors_and_x11_protocol,
        ),
        (
            "onboard-buttons-and-macro-bytecode-8100",
            "Lot D: 0x8100 button bindings (32..96), macro sector 6 backup/write, RO 0 TX, CLI set-button",
            scenario_onboard_buttons_and_macro_bytecode_8100,
        ),
        (
            "gamemode-fn-inversion-and-custom-per-key-themes",
            "Lot D: 0x4521/0x4522 Game Mode, 0x40A3 Fn inversion, custom per-key themes, RO 0 TX, CLI",
            scenario_gamemode_fn_inversion_and_custom_per_key_themes,
        ),
        (
            "multi-device-lightsync-sync-and-ro-isolation",
            "Lot E: multi-device LIGHTSYNC RGB sync across G502 X PLUS + G915 X TKL with Bolt RO 0 TX",
            scenario_multi_device_lightsync_sync_and_ro_isolation,
        ),
        (
            "headless-daemon-hotplug-and-battery-alert-hysteresis",
            "Lot E: headless daemon 400ms hot-plug debounce, 0x2202/0x8061 auto-switch, battery hysteresis, CLI",
            scenario_headless_daemon_hotplug_and_battery_alert_hysteresis,
        ),
        (
            "anonymized-bug-report-and-opt-in-update-check",
            "Lot F: read-only bug report redaction (0 write TX), SemVer ordering, origin guard, offline CLI check-update",
            scenario_anonymized_bug_report_and_opt_in_update_check,
        ),
        (
            "antibrick-non-idempotent-flash-write-abort",
            "Anti-brick: non-idempotent 0x8100 flash write timeout abort (zero double-chunk TX, best-effort fn 8 abort)",
            scenario_antibrick_non_idempotent_flash_write_abort,
        ),
        (
            "antibrick-post-write-readback-rollback",
            "Anti-brick: post-write readback mismatch 1-shot rollback recovery + read-only latch on double failure",
            scenario_antibrick_post_write_readback_rollback,
        ),
        (
            "antibrick-wire-sector0-and-rom-block",
            "Anti-brick: wire-level sector-0 and ROM-sector (>= 0x0100) write block (0 TX)",
            scenario_antibrick_wire_sector0_and_rom_block,
        ),
        (
            "antibrick-eng-hidden-obsolete-and-forbidden-ranges",
            "Anti-brick: eng_hidden/obsolete feature flags and forbidden DFU/engineering/hidden ranges (0 TX)",
            scenario_antibrick_eng_hidden_obsolete_and_forbidden_ranges,
        ),
        (
            "antibrick-sleep-wake-and-unsolicited-events",
            "Anti-brick: sleeping wireless wake retry + interleaved unsolicited HID++ event resilience",
            scenario_antibrick_sleep_wake_and_unsolicited_events,
        ),
        (
            "antibrick-ghub-coexistence-busy-backoff",
            "Anti-brick: G HUB coexistence busy (0x09/0x0B) backoff without state corruption",
            scenario_antibrick_ghub_coexistence_busy_backoff,
        ),
        (
            "parity-extended-lighting-zones",
            "0x8071 Wave/Starlight/Ripple + multi-zone lighting (and fail-closed on unadvertised effect)",
            scenario_parity_extended_lighting_zones,
        ),
        (
            "parity-angle-snapping-2230",
            "0x2230 Angle Snapping read/write + fail-closed when absent",
            scenario_parity_angle_snapping_2230,
        ),
        (
            "parity-smartshift-2110-2111",
            "0x2110/0x2111 SmartShift ratchet/free-spin + threshold read/write",
            scenario_parity_smartshift_2110_2111,
        ),
        (
            "parity-gkey-mkey-8010-8020",
            "0x8010/0x8020 G-keys software diversion & M1/M2/M3 bank readout (0 flash writes)",
            scenario_parity_gkey_mkey_8010_8020,
        ),
        (
            "parity-host-mode-gshift-dpi-and-4mode-macros",
            "Host Mode G-Shift layer + DPI Shift hold + 4-mode Software Macro scheduler",
            scenario_parity_host_mode_gshift_dpi_and_4mode_macros,
        ),
        (
            "parity-dynamic-lightsync-ram-only",
            "Dynamic LIGHTSYNC (ScreenSampler + AudioVisualizer + MultiDeviceSync) RAM-only frames",
            scenario_parity_dynamic_lightsync_ram_only,
        ),
        (
            "parity-autoswitch-copy-onboard-apo-battery-cli",
            "Full-payload SoftwareProfile auto-switch + copy-to-onboard + export-apo + battery-estimate CLI",
            scenario_parity_autoswitch_copy_onboard_apo_battery_cli,
        ),
    ];

    let scenarios = entries
        .into_iter()
        .map(|(id, title, func)| {
            let mut ctx = ScenarioCtx::new();
            match func(&mut ctx) {
                Ok(detail) => SelfTestScenarioResult {
                    id: id.to_string(),
                    title: title.to_string(),
                    passed: true,
                    frames_exchanged: ctx.frames,
                    checks_passed: ctx.checks,
                    detail,
                },
                Err(detail) => SelfTestScenarioResult {
                    id: id.to_string(),
                    title: title.to_string(),
                    passed: false,
                    frames_exchanged: ctx.frames,
                    checks_passed: ctx.checks,
                    detail,
                },
            }
        })
        .collect();

    SelfTestReport { scenarios }
}

fn single_rx_iface(usb_id: UsbId, tag: u32) -> Result<hid_windows::HidCollectionInfo, String> {
    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(usb_id, tag));
    let ifaces = bus.enumerate_interfaces();
    if ifaces.len() != 1 {
        return Err(format!(
            "expected 1 deduped interface, got {}",
            ifaces.len()
        ));
    }
    Ok(ifaces.into_iter().next().unwrap())
}

fn open_and_probe(
    iface: &hid_windows::HidCollectionInfo,
    rx: VirtualReceiverFirmware,
) -> Result<ProbeOutcome, String> {
    let mut probe_transport =
        VirtualHidTransport::open(iface, 0xFF, rx).map_err(|e| format!("open failed: {e}"))?;
    let found = probe_transport
        .probe_device_indices()
        .map_err(|e| format!("probe failed: {e}"))?;
    let sleeps = probe_transport.total_sleeps_ms();
    let frames = probe_transport
        .recorded_exchanges()
        .iter()
        .map(|ex| ex.rx_frames.len())
        .sum();
    Ok(ProbeOutcome {
        found,
        rx: probe_transport.into_responder(),
        sleeps,
        frames,
    })
}

fn scenario_g_pro_x_superlight(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0x1111_0001)?;
    ctx.check(
        iface.sibling_short_path.is_some(),
        "missing sibling short path",
    )?;

    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g_pro_x_superlight());

    let ProbeOutcome {
        found,
        rx,
        sleeps: probe_sleeps,
        frames: probe_frames,
    } = open_and_probe(&iface, rx)?;
    ctx.frames += probe_frames;
    ctx.check(
        found.len() == 1 && found[0].0 == 0x01,
        "expected slot 0x01 responsive",
    )?;
    ctx.check(probe_sleeps.is_empty(), "expected 0 probe sleeps")?;

    let transport = VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?;
    let mut session = DeviceSession::new(transport);
    session.discover().map_err(|e| e.to_string())?;
    let info = session.identify_device();
    ctx.check(info.id == "g-pro-x-lightspeed", "wrong catalog id")?;
    ctx.check(info.kind == DeviceKind::Mouse, "wrong device kind")?;

    let (bat_fid, bat) = session
        .read_battery_with_source()
        .map_err(|e| e.to_string())?;
    ctx.check(
        bat_fid == FeatureId::BATTERY_VOLTAGE,
        "expected 0x1001 battery",
    )?;
    ctx.check(
        bat.percentage == 87,
        &format!("expected 87%, got {}%", bat.percentage),
    )?;

    let dpi_before = session.read_dpi().map_err(|e| e.to_string())?;
    ctx.check(
        dpi_before.current().map(|s| s.x) == Some(800),
        "expected 800 DPI",
    )?;
    session
        .set_dpi(DpiStage::symmetric(0, 1600).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    ctx.check(
        session
            .read_dpi()
            .map_err(|e| e.to_string())?
            .current()
            .map(|s| s.x)
            == Some(1600),
        "DPI write did not persist",
    )?;

    let rate = session.read_polling_rate().map_err(|e| e.to_string())?;
    ctx.check(rate == PollingRate::Hz1000, "expected 1000 Hz")?;
    session
        .set_polling_rate(PollingRate::Hz500)
        .map_err(|e| e.to_string())?;
    ctx.check(
        session.read_polling_rate().map_err(|e| e.to_string())? == PollingRate::Hz500,
        "polling rate write did not persist",
    )?;

    let (raw_before, _profile) = session.read_onboard_profile(0).map_err(|e| e.to_string())?;
    ctx.check(verify_sector_crc(&raw_before), "initial sector CRC invalid")?;

    let mut target = OnboardProfile::new(0, "Competitive".to_string());
    target.polling_rate = Some(PollingRate::Hz1000);
    target.dpi = Some(
        domain::DpiConfig::new(
            1,
            vec![
                DpiStage::symmetric(0, 400).map_err(|e| e.to_string())?,
                DpiStage::symmetric(1, 1600).map_err(|e| e.to_string())?,
            ],
        )
        .map_err(|e| e.to_string())?,
    );
    let mut backups = InMemoryBackupStore::new();
    let backup = session
        .write_onboard_profile(&target, &mut backups, 1_700_000_000)
        .map_err(|e| e.to_string())?;
    ctx.check(backups.all_backups().len() == 1, "missing pre-write backup")?;
    ctx.check(!backup.raw_payload_hex.is_empty(), "empty backup payload")?;

    let (raw_after, _) = session.read_onboard_profile(0).map_err(|e| e.to_string())?;
    ctx.check(verify_sector_crc(&raw_after), "updated sector CRC invalid")?;
    ctx.check(raw_after[1] == 1, "active DPI index not updated in sector")?;

    ctx.count_frames(session.transport());
    let rx_after = session.transport().responder();
    ctx.check(
        rx_after.malformed_requests_rejected == 0,
        "malformed wire requests sent",
    )?;
    Ok(
        "Superlight slot 0x01, 4043mV->87%, 0x2201, 0x8060, and 0x8100 fmt3 CRC write verified"
            .into(),
    )
}

fn scenario_g_pro_x_superlight_2(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC54D), 0x1111_0002)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g_pro_x_superlight_2());

    let ProbeOutcome {
        found,
        rx,
        frames: probe_frames,
        ..
    } = open_and_probe(&iface, rx)?;
    ctx.frames += probe_frames;
    ctx.check(found.len() == 1 && found[0].0 == 0x01, "expected slot 0x01")?;

    let transport = VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?;
    let mut session = DeviceSession::new(transport);
    session.discover().map_err(|e| e.to_string())?;
    let info = session.identify_device();
    ctx.check(info.id == "g-pro-x-superlight-2", "wrong catalog id")?;

    let (bat_fid, bat) = session
        .read_battery_with_source()
        .map_err(|e| e.to_string())?;
    ctx.check(
        bat_fid == FeatureId::UNIFIED_BATTERY && bat.percentage == 91,
        "unexpected 0x1004 battery",
    )?;

    let caps = session.read_dpi_capabilities().map_err(|e| e.to_string())?;
    ctx.check(
        caps.supports_independent_y && caps.supports_lod,
        "missing 0x2202 caps",
    )?;
    session
        .set_dpi(DpiStage::new(0, 1600, 1200).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let dpi_payload = session
        .transport()
        .responder()
        .slot(0x01)
        .and_then(|s| s.last_dpi_write_payload.clone())
        .ok_or("missing 0x2202 write payload")?;
    ctx.check(dpi_payload[5] == 2, "LOD=2 byte not preserved on wire")?;
    ctx.check(
        u16::from_be_bytes([dpi_payload[1], dpi_payload[2]]) == 1600,
        "wrong dpiX on wire",
    )?;
    ctx.check(
        u16::from_be_bytes([dpi_payload[3], dpi_payload[4]]) == 1200,
        "wrong dpiY on wire",
    )?;

    let rates = session
        .read_supported_polling_rates()
        .map_err(|e| e.to_string())?;
    ctx.check(
        rates.contains(&PollingRate::Hz8000),
        "missing 8 kHz capability",
    )?;
    session
        .set_polling_rate(PollingRate::Hz8000)
        .map_err(|e| e.to_string())?;
    ctx.check(
        session.read_polling_rate().map_err(|e| e.to_string())? == PollingRate::Hz8000,
        "8 kHz write failed",
    )?;

    let mut target = OnboardProfile::new(0, "SL2".to_string());
    target.polling_rate = Some(PollingRate::Hz8000);
    let mut backups = InMemoryBackupStore::new();
    session
        .write_onboard_profile(&target, &mut backups, 1_700_000_001)
        .map_err(|e| e.to_string())?;
    ctx.check(backups.all_backups().len() == 1, "missing fmt5 backup")?;
    let (raw_after, _) = session.read_onboard_profile(0).map_err(|e| e.to_string())?;
    ctx.check(verify_sector_crc(&raw_after), "fmt5 sector CRC invalid")?;

    ctx.count_frames(session.transport());
    ctx.check(
        session.transport().responder().malformed_requests_rejected == 0,
        "malformed wire requests sent",
    )?;
    Ok("Superlight 2 0x1004=91%, 0x2202 1600x1200 LOD=2, 0x8061 8kHz, fmt5 CRC verified".into())
}

fn scenario_g502_hero_wired(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC08B), 0x1111_0003)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(DIRECT_DEVICE_INDEX, profiles::g502_hero_wired());

    let ProbeOutcome {
        found,
        rx,
        frames: probe_frames,
        ..
    } = open_and_probe(&iface, rx)?;
    ctx.frames += probe_frames;
    ctx.check(
        found.len() == 1 && found[0].0 == DIRECT_DEVICE_INDEX,
        "expected 0xFF",
    )?;

    let transport =
        VirtualHidTransport::open(&iface, DIRECT_DEVICE_INDEX, rx).map_err(|e| e.to_string())?;
    let mut session = DeviceSession::new(transport);
    session.discover().map_err(|e| e.to_string())?;
    let info = session.identify_device();
    ctx.check(info.id == "g502-hero", "wrong catalog id")?;
    ctx.check(
        session.read_battery().is_err(),
        "wired mouse should have no battery",
    )?;

    let dpi_before = session.read_dpi().map_err(|e| e.to_string())?;
    ctx.check(
        dpi_before.current().map(|s| s.x) == Some(1200),
        "expected 1200 DPI",
    )?;
    session
        .set_dpi(DpiStage::symmetric(0, 1600).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let rate = session.read_polling_rate().map_err(|e| e.to_string())?;
    ctx.check(rate == PollingRate::Hz1000, "expected 1000 Hz")?;
    session
        .set_polling_rate(PollingRate::Hz500)
        .map_err(|e| e.to_string())?;

    let zones = session
        .discover_lighting_zones()
        .map_err(|e| e.to_string())?;
    ctx.check(zones.len() == 2, "expected 2 ColorLeds zones")?;
    let cfg = LightingConfig::new(
        0,
        LightingEffect::Static {
            color: RgbColor::new(0x00, 0xA8, 0xFF),
        },
        100,
    )
    .map_err(|e| e.to_string())?;
    session.set_lighting(&cfg).map_err(|e| e.to_string())?;
    let dev = session
        .transport()
        .responder()
        .slot(DIRECT_DEVICE_INDEX)
        .ok_or("missing slot")?;
    ctx.check(
        dev.lighting_sw_control_active,
        "0x8070 setSwControl not sent",
    )?;
    ctx.check(
        dev.last_lighting_write
            .as_ref()
            .is_some_and(|w| w.len() == 13 && w[12] == 0),
        "expected 13B RAM-only 0x8070 setZoneEffect",
    )?;

    let mut target = OnboardProfile::new(0, "Hero".to_string());
    target.polling_rate = Some(PollingRate::Hz500);
    let mut backups = InMemoryBackupStore::new();
    session
        .write_onboard_profile(&target, &mut backups, 1_700_000_002)
        .map_err(|e| e.to_string())?;
    ctx.count_frames(session.transport());
    ctx.check(
        session.transport().responder().malformed_requests_rejected == 0,
        "malformed wire requests sent",
    )?;
    Ok(
        "G502 HERO 0xFF, no battery, 0x8070 dynamic zone/13B RAM effect, fmt3 write verified"
            .into(),
    )
}

fn scenario_g502_x_plus_host_mode(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0x1111_0004)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g502_x_plus_host_mode());

    let transport = VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?;
    let mut session = DeviceSession::new(transport);
    session.discover().map_err(|e| e.to_string())?;
    let info = session.identify_device();
    ctx.check(info.id == "g502-x-plus", "wrong catalog id")?;
    ctx.check(
        session.get_onboard_mode().map_err(|e| e.to_string())? == OnboardMode::Host,
        "expected Host mode",
    )?;

    let cfg = LightingConfig::new(
        0,
        LightingEffect::Static {
            color: RgbColor::new(0xFF, 0x20, 0x80),
        },
        100,
    )
    .map_err(|e| e.to_string())?;
    session.set_lighting(&cfg).map_err(|e| e.to_string())?;

    session
        .set_dpi(DpiStage::symmetric(0, 2400).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let dev = session
        .transport()
        .responder()
        .slot(0x01)
        .ok_or("missing slot")?;
    let dpi_payload = dev
        .last_dpi_write_payload
        .as_ref()
        .ok_or("missing 0x2202 payload")?;
    ctx.check(
        dpi_payload[3] == 0 && dpi_payload[4] == 0,
        "dpiY must be [0,0] when !independent_y",
    )?;
    ctx.check(dpi_payload[5] == 2, "LOD=2 must be preserved")?;
    ctx.check(
        dev.lighting_sw_control_active,
        "RGB sw control should remain active",
    )?;
    ctx.check(
        dev.onboard_flash_write_count == 0,
        "Host mode DPI sync must not write flash",
    )?;

    ctx.count_frames(session.transport());
    ctx.check(
        session.transport().responder().malformed_requests_rejected == 0,
        "malformed wire requests sent",
    )?;
    Ok(
        "G502 X PLUS dpiY=[0,0], 0x8071 swControl, Host mode live DPI sync with 0 flash writes"
            .into(),
    )
}

fn scenario_g305_unwritten_sector(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC53F), 0x1111_0005)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g305_lightspeed());

    let transport = VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?;
    let mut session = DeviceSession::new(transport);
    session.discover().map_err(|e| e.to_string())?;
    let info = session.identify_device();
    ctx.check(info.id == "g305-lightspeed", "wrong catalog id")?;

    let (bat_fid, bat) = session
        .read_battery_with_source()
        .map_err(|e| e.to_string())?;
    ctx.check(
        bat_fid == FeatureId::BATTERY_STATUS && bat.percentage == 65,
        "expected 0x1000=65%",
    )?;

    let sector_err = session.read_onboard_profile(0);
    ctx.check(
        matches!(sector_err, Err(DomainError::Protocol { code: 0x02, .. })),
        "expected G305 unwritten sector INVALID_ARGUMENT",
    )?;

    session
        .set_dpi(DpiStage::symmetric(0, 1600).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    session
        .set_polling_rate(PollingRate::Hz500)
        .map_err(|e| e.to_string())?;
    ctx.check(
        session.read_polling_rate().map_err(|e| e.to_string())? == PollingRate::Hz500,
        "live polling fallback failed",
    )?;
    ctx.count_frames(session.transport());
    Ok("G305 0x1000=65%, unwritten 0x8100 -> 0x02, live DPI/polling fallback verified".into())
}

fn scenario_dual_c547_mouse_and_g915x_tkl(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let mut bus = VirtualHidBus::new();
    let rx_id = UsbId::logitech(0xC547);
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        rx_id,
        0x1111_1111,
    ));
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        rx_id,
        0x2222_2222,
    ));
    let ifaces = bus.enumerate_interfaces();
    ctx.check(
        ifaces.len() == 2,
        "dual 0xC547 dongles must remain distinct",
    )?;

    let mut rx_mouse = VirtualReceiverFirmware::lightspeed_20b();
    rx_mouse.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut rx_kb = VirtualReceiverFirmware::lightspeed_20b();
    rx_kb.attach_slot(0x01, profiles::g915_x_lightspeed_tkl());

    let mut mouse_session = DeviceSession::new(
        VirtualHidTransport::open(&ifaces[0], 0x01, rx_mouse).map_err(|e| e.to_string())?,
    );
    let mut kb_session = DeviceSession::new(
        VirtualHidTransport::open(&ifaces[1], 0x01, rx_kb).map_err(|e| e.to_string())?,
    );
    mouse_session.discover().map_err(|e| e.to_string())?;
    kb_session.discover().map_err(|e| e.to_string())?;

    let mouse_info = mouse_session.identify_device();
    let kb_info = kb_session.identify_device();
    ctx.check(
        mouse_info.kind == DeviceKind::Mouse,
        "dongle A should be Mouse",
    )?;
    ctx.check(
        kb_info.kind == DeviceKind::Keyboard,
        "dongle B should be Keyboard",
    )?;
    ctx.check(
        kb_info.id == "g915-x-lightspeed-tkl",
        "wrong keyboard catalog id",
    )?;

    let kb_bat = kb_session.read_battery().map_err(|e| e.to_string())?;
    ctx.check(
        kb_bat.percentage == 50,
        "discrete 0x1004 level bit 0x04 should map to 50%",
    )?;

    let zones = kb_session
        .discover_lighting_zones()
        .map_err(|e| e.to_string())?;
    ctx.check(
        zones.iter().any(|z| z.zone_id == 1 && z.location == 0x0042),
        "wrong G915 X zone metadata",
    )?;

    let cfg = LightingConfig::new(
        1,
        LightingEffect::Static {
            color: RgbColor::new(0x10, 0xF0, 0xA0),
        },
        100,
    )
    .map_err(|e| e.to_string())?;
    kb_session.set_lighting(&cfg).map_err(|e| e.to_string())?;

    let kb_rx = kb_session.transport().responder();
    ctx.check(
        kb_rx.total_onboard_flash_writes == 0,
        "keyboard RGB must emit 0 flash writes",
    )?;
    ctx.check(
        kb_rx.total_set_mode_host_calls == 0,
        "keyboard RGB must emit 0 setMode(Host) frames",
    )?;
    ctx.check(
        kb_rx.malformed_requests_rejected == 0,
        "malformed wire requests sent",
    )?;
    ctx.count_frames(mouse_session.transport());
    ctx.count_frames(kb_session.transport());
    Ok("Dual 0xC547 distinct, G915 X discrete 50%, zone 1/0x0042 live RGB with 0 flash/Host writes".into())
}

fn scenario_multi_slot_c547_mouse_plus_g515(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0x3333_0001)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g_pro_x_superlight());
    rx.attach_slot(0x02, profiles::g515_lightspeed_tkl());

    let ProbeOutcome {
        found,
        rx,
        sleeps: probe_sleeps,
        frames: probe_frames,
    } = open_and_probe(&iface, rx)?;
    ctx.frames += probe_frames;
    let found_indices: Vec<u8> = found.iter().map(|(idx, _)| *idx).collect();
    ctx.check(
        found_indices == vec![0x01, 0x02],
        &format!("expected slots [1,2], got {found_indices:?}"),
    )?;
    ctx.check(
        probe_sleeps.is_empty(),
        "offline slots must trigger 0 probe sleeps",
    )?;
    ctx.check(
        rx.offline_slot_responses
            .iter()
            .filter(|(idx, _)| (0x03..=0x06).contains(idx))
            .all(|(_, ch)| *ch == WireChannel::SiblingShort),
        "offline slots should arrive on SiblingShort",
    )?;

    let mut mouse_session = DeviceSession::new(
        VirtualHidTransport::open(&iface, 0x01, rx.clone()).map_err(|e| e.to_string())?,
    );
    let mut kb_session =
        DeviceSession::new(VirtualHidTransport::open(&iface, 0x02, rx).map_err(|e| e.to_string())?);
    mouse_session.discover().map_err(|e| e.to_string())?;
    kb_session.discover().map_err(|e| e.to_string())?;

    ctx.check(
        mouse_session.identify_device().kind == DeviceKind::Mouse,
        "slot 1 must be Mouse",
    )?;
    let g515 = kb_session.identify_device();
    ctx.check(
        g515.id == "g515-lightspeed-tkl" && g515.kind == DeviceKind::Keyboard,
        "slot 2 must be G515 Keyboard",
    )?;
    ctx.count_frames(mouse_session.transport());
    ctx.count_frames(kb_session.transport());
    Ok("Single 0xC547 discovered slot 1 Mouse + slot 2 G515 with 0 offline probe sleeps".into())
}

fn scenario_g915_tkl_408e(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC545), 0x4444_0001)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g915_tkl());

    let mut session =
        DeviceSession::new(VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?);
    session.discover().map_err(|e| e.to_string())?;
    let info = session.identify_device();
    ctx.check(
        info.id == "g915-tkl" && info.kind == DeviceKind::Keyboard,
        "wrong G915 TKL id",
    )?;

    let (bat_fid, bat) = session
        .read_battery_with_source()
        .map_err(|e| e.to_string())?;
    ctx.check(
        bat_fid == FeatureId::BATTERY_VOLTAGE && bat.percentage == 82,
        &format!("expected 0x1001 4003mV->82%, got {}%", bat.percentage),
    )?;

    let cfg = LightingConfig::new(
        0,
        LightingEffect::Static {
            color: RgbColor::new(0x00, 0xFF, 0x40),
        },
        100,
    )
    .map_err(|e| e.to_string())?;
    session.set_lighting(&cfg).map_err(|e| e.to_string())?;

    let mut backups = InMemoryBackupStore::new();
    let write_res = session.write_onboard_profile(
        &OnboardProfile::new(0, "Blocked".to_string()),
        &mut backups,
        0,
    );
    ctx.check(
        matches!(write_res, Err(DomainError::ReadOnlyMode { .. })),
        "fmt 4 must fail closed",
    )?;
    ctx.check(
        session.transport().responder().total_onboard_flash_writes == 0,
        "fmt 4 emitted flash writes",
    )?;
    ctx.count_frames(session.transport());
    Ok("G915 TKL 408E 0x1001=82%, 0x8071 RGB, fmt4 fail-closed with 0 flash writes".into())
}

fn scenario_headsets_gprox_and_g733(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface_a = single_rx_iface(UsbId::logitech(0x0ABA), 0x5555_0001)?;
    let mut rx_a = VirtualReceiverFirmware::lightspeed_20b();
    rx_a.attach_slot(DIRECT_DEVICE_INDEX, profiles::g_pro_x_wireless_headset());
    let mut hs_a = DeviceSession::new(
        VirtualHidTransport::open(&iface_a, DIRECT_DEVICE_INDEX, rx_a)
            .map_err(|e| e.to_string())?,
    );
    hs_a.discover().map_err(|e| e.to_string())?;
    let (fid_a, bat_a) = hs_a.read_battery_with_source().map_err(|e| e.to_string())?;
    ctx.check(
        fid_a == FeatureId::ADC_MEASUREMENT && bat_a.percentage == 87,
        "G PRO X ADC mismatch",
    )?;
    ctx.check(
        hs_a.read_sidetone()
            .map_err(|e| e.to_string())?
            .as_percent()
            == 40,
        "expected sidetone 40%",
    )?;
    hs_a.set_sidetone(SidetoneLevel::new(75).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    ctx.check(
        hs_a.read_sidetone()
            .map_err(|e| e.to_string())?
            .as_percent()
            == 75,
        "sidetone write mismatch",
    )?;
    ctx.count_frames(hs_a.transport());

    let iface_b = single_rx_iface(UsbId::logitech(0x0AB5), 0x5555_0002)?;
    let mut rx_b = VirtualReceiverFirmware::lightspeed_20b();
    rx_b.attach_slot(DIRECT_DEVICE_INDEX, profiles::g733_headset());
    let mut hs_b = DeviceSession::new(
        VirtualHidTransport::open(&iface_b, DIRECT_DEVICE_INDEX, rx_b)
            .map_err(|e| e.to_string())?,
    );
    hs_b.discover().map_err(|e| e.to_string())?;
    let (fid_b, bat_b) = hs_b.read_battery_with_source().map_err(|e| e.to_string())?;
    ctx.check(
        fid_b == FeatureId::ADC_MEASUREMENT && bat_b.percentage == 91,
        "G733 ADC mismatch",
    )?;
    hs_b.set_sidetone(SidetoneLevel::new(20).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let cfg = LightingConfig::new(
        0,
        LightingEffect::Static {
            color: RgbColor::new(0x80, 0x00, 0xFF),
        },
        100,
    )
    .map_err(|e| e.to_string())?;
    hs_b.set_lighting(&cfg).map_err(|e| e.to_string())?;
    ctx.check(
        hs_b.transport()
            .responder()
            .slot(DIRECT_DEVICE_INDEX)
            .is_some_and(|d| d.lighting_sw_control_active),
        "G733 0x8070 RGB failed",
    )?;
    ctx.count_frames(hs_b.transport());
    Ok("G PRO X Wireless (0x0ABA) + G733 (0x0AB5) ADC, sidetone 0..=100, and RGB verified".into())
}

fn scenario_headset_gprox2_centurion(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0x0AF7), 0x6666_0001)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(DIRECT_DEVICE_INDEX, profiles::g_pro_x_2_centurion_headset());

    let ProbeOutcome {
        found,
        rx,
        sleeps: probe_sleeps,
        frames: probe_frames,
    } = open_and_probe(&iface, rx)?;
    ctx.frames += probe_frames;
    ctx.check(
        found.is_empty(),
        "Centurion-only device must not answer HID++ probe",
    )?;
    ctx.check(
        probe_sleeps.is_empty(),
        "Centurion-only probe must perform 0 sleeps",
    )?;

    let mut session = DeviceSession::new(
        VirtualHidTransport::open(&iface, DIRECT_DEVICE_INDEX, rx).map_err(|e| e.to_string())?,
    );
    let disc = session.discover();
    ctx.check(
        disc.is_err(),
        "Centurion-only device should fail HID++ discovery",
    )?;
    ctx.check(
        session.is_read_only(),
        "Centurion-only session must latch read-only",
    )?;
    let tx_after_discover = session.transport().recorded_exchanges().len();
    ctx.check(
        tx_after_discover == 1,
        "expected exactly 1 timed-out ping TX during discover",
    )?;
    let write_res = session.set_sidetone(SidetoneLevel::new(50).map_err(|e| e.to_string())?);
    ctx.check(
        matches!(write_res, Err(DomainError::ReadOnlyMode { .. })),
        "write must be blocked",
    )?;
    ctx.check(
        session.transport().recorded_exchanges().len() == tx_after_discover,
        "blocked set_sidetone emitted raw TX frame",
    )?;
    ctx.check(
        session.transport().responder().total_write_commands == 0,
        "expected 0 write frames",
    )?;
    ctx.check(
        session.transport().responder().malformed_requests_rejected == 0,
        "malformed wire requests sent",
    )?;
    ctx.count_frames(session.transport());
    Ok("G PRO X 2 (0x0AF7) silent probe, timed-out ping, latched RO, 0 write TX".into())
}

fn scenario_chaos_fault_injection(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0x7777_0001)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    let mut fw = profiles::g_pro_x_superlight();
    let mut bcast = vec![0u8; 20];
    bcast[0] = ReportId::Long.as_byte();
    bcast[1] = 0x01;
    bcast[2] = 0x04;
    bcast[3] = 0x00;
    bcast[4] = 0x42;
    fw.unsolicited_prefix_frames
        .push(RawWireFrame::primary(bcast));
    fw.sleep_wake_failures_remaining = 1;
    rx.attach_slot(0x01, fw);

    let mut session =
        DeviceSession::new(VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?);
    let ping_req = root::encode_ping(0x01, 0x5A).map_err(|e| e.to_string())?;
    let ping_resp = session
        .transport_mut()
        .exchange(&ping_req)
        .map_err(|e| e.to_string())?;
    let ver = root::decode_ping(&ping_resp, 0x5A).map_err(|e| e.to_string())?;
    ctx.check(
        ver.major == 4 && ver.minor == 2,
        "sleep-wake ping recovery failed",
    )?;
    ctx.check(
        session.transport().total_sleeps_ms() == vec![40],
        "expected [40] sleep-wake backoff",
    )?;
    ctx.count_frames(session.transport());

    session.transport_mut().clear_recorded_exchanges();
    session
        .transport_mut()
        .responder_mut()
        .slot_mut(0x01)
        .unwrap()
        .busy_failures_remaining = 1;
    let ping_resp2 = session
        .transport_mut()
        .exchange(&ping_req)
        .map_err(|e| e.to_string())?;
    let ver2 = root::decode_ping(&ping_resp2, 0x5A).map_err(|e| e.to_string())?;
    ctx.check(
        ver2.major == 4 && ver2.minor == 2,
        "busy ping recovery failed",
    )?;
    ctx.check(
        session.transport().total_sleeps_ms() == vec![40],
        "expected [40] busy backoff",
    )?;

    session.discover().map_err(|e| e.to_string())?;
    ctx.check(
        session
            .read_battery()
            .map_err(|e| e.to_string())?
            .percentage
            == 87,
        "corrupted post-chaos battery",
    )?;
    ctx.count_frames(session.transport());
    Ok(
        "Broadcasts ignored, 0x8F/0x09 sleep-wake [40] and 0xFF/0x08 busy [40] recovered cleanly"
            .into(),
    )
}

fn scenario_safety_guards_and_ro_probe(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0x8888_0001)?;
    let mut rx_crc = VirtualReceiverFirmware::lightspeed_20b();
    let mut fw_crc = profiles::g_pro_x_superlight();
    fw_crc.corrupt_onboard_crc = true;
    rx_crc.attach_slot(0x01, fw_crc);
    let mut s_crc = DeviceSession::new(
        VirtualHidTransport::open(&iface, 0x01, rx_crc).map_err(|e| e.to_string())?,
    );
    s_crc.discover().map_err(|e| e.to_string())?;
    let mut backups = InMemoryBackupStore::new();
    let crc_res = s_crc.write_onboard_profile(
        &OnboardProfile::new(0, "BadCRC".to_string()),
        &mut backups,
        0,
    );
    ctx.check(
        matches!(crc_res, Err(DomainError::ReadOnlyMode { .. })),
        "corrupt CRC must fail closed",
    )?;
    ctx.check(
        backups.all_backups().is_empty(),
        "corrupt CRC must not save a backup",
    )?;
    ctx.check(
        s_crc.transport().responder().total_onboard_flash_writes == 0,
        "corrupt CRC wrote flash",
    )?;
    ctx.check(
        s_crc.transport().responder().malformed_requests_rejected == 0,
        "corrupt CRC scenario sent malformed wire request",
    )?;
    ctx.count_frames(s_crc.transport());

    let mut rx_dfu = VirtualReceiverFirmware::lightspeed_20b();
    rx_dfu.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut s_dfu = DeviceSession::new(
        VirtualHidTransport::open(&iface, 0x01, rx_dfu).map_err(|e| e.to_string())?,
    );
    s_dfu.discover().map_err(|e| e.to_string())?;
    let dfu_tx_before = s_dfu.transport().recorded_exchanges().len();
    let bootloader_fid = FeatureId(u16::from_be_bytes([0x00, 208]));
    let dfu_res = s_dfu.write_feature_checked(bootloader_fid, ReportId::Short, 0, &[0x01]);
    ctx.check(
        matches!(dfu_res, Err(DomainError::ReadOnlyMode { .. })),
        "bootloader feature ID must fail closed",
    )?;
    ctx.check(
        s_dfu.transport().recorded_exchanges().len() == dfu_tx_before,
        "bootloader feature ID emitted raw TX frame",
    )?;
    ctx.check(
        s_dfu.transport().responder().total_write_commands == 0,
        "bootloader feature ID emitted write bytes",
    )?;
    ctx.check(
        s_dfu.transport().responder().malformed_requests_rejected == 0,
        "bootloader scenario sent malformed wire request",
    )?;
    ctx.count_frames(s_dfu.transport());

    let mut rx_unk = VirtualReceiverFirmware::lightspeed_20b();
    rx_unk.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut s_unk = DeviceSession::new(
        VirtualHidTransport::open(&iface, 0x01, rx_unk).map_err(|e| e.to_string())?,
    );
    s_unk.discover().map_err(|e| e.to_string())?;
    let unk_tx_before = s_unk.transport().recorded_exchanges().len();
    let unk_res = s_unk.write_feature_checked(FeatureId(0xDEAD), ReportId::Short, 0, &[0x01]);
    ctx.check(
        matches!(unk_res, Err(DomainError::ReadOnlyMode { .. })),
        "unknown 0xDEAD must fail closed",
    )?;
    ctx.check(
        s_unk.transport().recorded_exchanges().len() == unk_tx_before,
        "unknown 0xDEAD emitted raw TX frame",
    )?;
    ctx.check(
        s_unk.transport().responder().total_write_commands == 0,
        "unknown 0xDEAD emitted write bytes",
    )?;
    ctx.check(
        s_unk.transport().responder().malformed_requests_rejected == 0,
        "unknown 0xDEAD scenario sent malformed wire request",
    )?;
    ctx.count_frames(s_unk.transport());

    let bolt_info = classify_usb_device(UsbId::logitech(0xC548));
    ctx.check(
        bolt_info.read_only_reason.is_some(),
        "Bolt 0xC548 must start read-only",
    )?;
    let bolt_iface = single_rx_iface(UsbId::logitech(0xC548), 0x8888_0002)?;
    let mut rx_bolt = VirtualReceiverFirmware::lightspeed_20b();
    rx_bolt.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut s_bolt = DeviceSession::new(
        VirtualHidTransport::open(&bolt_iface, 0x01, rx_bolt).map_err(|e| e.to_string())?,
    );
    s_bolt.discover().map_err(|e| e.to_string())?;
    let bolt_tx_before = s_bolt.transport().recorded_exchanges().len();
    let bolt_write = s_bolt.set_polling_rate(PollingRate::Hz500);
    ctx.check(
        matches!(bolt_write, Err(DomainError::ReadOnlyMode { .. })),
        "Bolt write must be blocked",
    )?;
    ctx.check(
        s_bolt.transport().recorded_exchanges().len() == bolt_tx_before,
        "Bolt write emitted raw TX frame",
    )?;
    ctx.check(
        s_bolt.transport().responder().total_write_commands == 0,
        "Bolt emitted write bytes",
    )?;
    ctx.check(
        s_bolt.transport().responder().malformed_requests_rejected == 0,
        "Bolt scenario sent malformed wire request",
    )?;
    ctx.count_frames(s_bolt.transport());

    let all_profiles: Vec<(bool, fn() -> VirtualDeviceFirmware)> = vec![
        (true, profiles::g_pro_x_superlight),
        (true, profiles::g_pro_x_superlight_2),
        (true, profiles::g502_hero_wired),
        (true, profiles::g502_x_plus_host_mode),
        (true, profiles::g305_lightspeed),
        (true, profiles::g915_x_lightspeed_tkl),
        (true, profiles::g515_lightspeed_tkl),
        (true, profiles::g915_tkl),
        (true, profiles::g_pro_x_wireless_headset),
        (true, profiles::g733_headset),
        (false, profiles::g_pro_x_2_centurion_headset),
    ];
    for (expect_discover_ok, build) in all_profiles {
        let mut rx_ro = VirtualReceiverFirmware::lightspeed_20b();
        rx_ro.attach_slot(0x01, build());
        let mut s_ro = DeviceSession::new(
            VirtualHidTransport::open(&iface, 0x01, rx_ro).map_err(|e| e.to_string())?,
        );
        let disc = s_ro.discover();
        ctx.check(
            disc.is_ok() == expect_discover_ok,
            "unexpected discover() outcome during 11-profile RO probe",
        )?;
        if expect_discover_ok {
            let _ = s_ro.identify_device();
            let _ = s_ro.read_battery_with_source();
            let _ = s_ro.read_dpi_capabilities();
            let _ = s_ro.read_dpi();
            let _ = s_ro.read_supported_polling_rates();
            let _ = s_ro.read_polling_rate();
            let _ = s_ro.read_onboard_description();
            let _ = s_ro.get_onboard_mode();
            let _ = s_ro.get_current_profile_sector();
            let _ = s_ro.discover_lighting_zones();
            let _ = s_ro.read_sidetone();
        }
        ctx.check(
            s_ro.transport().responder().total_write_commands == 0,
            "read-only probe emitted a write frame",
        )?;
        ctx.check(
            s_ro.transport().responder().malformed_requests_rejected == 0,
            "read-only probe sent malformed wire request",
        )?;
        ctx.count_frames(s_ro.transport());
    }

    Ok(
        "Corrupt CRC, bootloader/0xDEAD IDs, Bolt 0xC548, and 11-profile RO probe emitted 0 writes"
            .into(),
    )
}

fn scenario_lot_a_auto_switch_and_tray_badge(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC54D),
        0x9999_0001,
    ));
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0x0AF7),
        0x9999_0002,
    ));
    let ifaces = bus.enumerate_interfaces();
    ctx.check(ifaces.len() == 2, "expected 2 virtual USB interfaces")?;

    let mut rx_sl2 = VirtualReceiverFirmware::lightspeed_20b();
    rx_sl2.attach_slot(0x01, profiles::g_pro_x_superlight_2());
    let sl2_session = DeviceSession::new(
        VirtualHidTransport::open(&ifaces[0], 0x01, rx_sl2).map_err(|e| e.to_string())?,
    );

    let mut rx_ro = VirtualReceiverFirmware::lightspeed_20b();
    rx_ro.attach_slot(DIRECT_DEVICE_INDEX, profiles::g_pro_x_2_centurion_headset());
    let ro_session = DeviceSession::new(
        VirtualHidTransport::open(&ifaces[1], DIRECT_DEVICE_INDEX, rx_ro)
            .map_err(|e| e.to_string())?,
    );

    let bolt_info = classify_usb_device(UsbId::logitech(0xC548));
    ctx.check(
        bolt_info.read_only_reason.is_some(),
        "Bolt 0xC548 must remain read-only",
    )?;

    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_virtual_session(sl2_session);
    controller.add_hydrated_virtual_session(ro_session);
    ctx.check(
        controller.devices.len() == 2,
        "expected SL2 and RO headset hydrated",
    )?;

    let ro_device_id = controller.devices[1].summary.id.clone();
    let baseline_dpi = controller.devices[0]
        .panel
        .dpi
        .as_ref()
        .and_then(|d| d.current())
        .ok_or("missing hydrated SL2 baseline DPI")?;
    let baseline_rate = controller.devices[0]
        .panel
        .polling_rate
        .unwrap_or(PollingRate::Hz1000);

    let mut cfg = AutoSwitchConfig::default();
    cfg.upsert_rule(
        AppProfileRule::new(
            "cs2-sl2",
            "cs2.exe",
            "Counter-Strike 2",
            "g-pro-x-superlight-2",
            None,
            Some(DpiStage::symmetric(1, 800).map_err(|e| e.to_string())?),
            Some(PollingRate::Hz4000),
            None,
            true,
        )
        .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    cfg.upsert_rule(
        AppProfileRule::new(
            "ro-block",
            "ro-game.exe",
            "Read-Only Guard",
            ro_device_id.clone(),
            None,
            Some(DpiStage::symmetric(0, 400).map_err(|e| e.to_string())?),
            Some(PollingRate::Hz500),
            None,
            true,
        )
        .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    static SELFTEST_NONCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nonce = SELFTEST_NONCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp_path = std::env::temp_dir().join(format!(
        "libreghub-selftest-autoswitch-{}-{nonce}.json",
        std::process::id()
    ));
    let _ = fs::remove_file(&tmp_path);
    let mut file_store = FileAutoSwitchStore::new(&tmp_path);
    file_store.save_config(&cfg).map_err(|e| e.to_string())?;
    let reloaded = file_store.load_config().map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&tmp_path);
    ctx.check(reloaded == cfg, "FileAutoSwitchStore round-trip mismatch")?;

    let mut mem_store = InMemoryAutoSwitchStore::new();
    mem_store.save_config(&cfg).map_err(|e| e.to_string())?;
    controller.auto_switch_config = reloaded;
    controller.set_auto_switch_store(Box::new(mem_store));

    if let Some(tx) = controller.virtual_transport_mut("g-pro-x-superlight-2") {
        tx.clear_recorded_exchanges();
    }
    if let Some(tx) = controller.virtual_transport_mut(&ro_device_id) {
        tx.clear_recorded_exchanges();
    }

    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some(r"C:\Games\Counter-Strike\cs2.exe".to_string()),
    });
    ctx.check(
        controller.active_auto_rule_id.as_deref() == Some("cs2-sl2"),
        "expected cs2-sl2 rule active",
    )?;

    let (tx_after_match, matched_dpi_payload, matched_rate) = {
        let tx = controller
            .virtual_transport("g-pro-x-superlight-2")
            .ok_or("missing SL2 virtual transport")?;
        let slot = tx.responder().slot(0x01).ok_or("missing SL2 slot 0x01")?;
        (
            tx.recorded_exchanges().len(),
            slot.last_dpi_write_payload.clone(),
            slot.polling.as_ref().map(|p| p.current_rate),
        )
    };
    let dpi_bytes = matched_dpi_payload.ok_or("missing 0x2202 write payload on cs2 match")?;
    ctx.check(
        u16::from_be_bytes([dpi_bytes[1], dpi_bytes[2]]) == 800,
        "expected 0x2202 dpiX=800 on cs2 match",
    )?;
    ctx.check(
        dpi_bytes[5] == 2,
        "expected 0x2202 LOD=2 preserved on cs2 match",
    )?;
    ctx.check(
        matched_rate == Some(PollingRate::Hz4000),
        "expected 0x8061 rate=4000Hz on cs2 match",
    )?;

    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("cs2.exe".to_string()),
    });
    let tx_after_dup = controller
        .virtual_transport("g-pro-x-superlight-2")
        .ok_or("missing SL2 virtual transport")?
        .recorded_exchanges()
        .len();
    ctx.check(
        tx_after_dup == tx_after_match,
        "duplicate cs2.exe emitted redundant raw TX frames",
    )?;

    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("explorer.exe".to_string()),
    });
    ctx.check(
        controller.active_auto_rule_id.is_none(),
        "expected active rule cleared on explorer.exe",
    )?;
    let (restored_dpi_payload, restored_rate) = {
        let tx = controller
            .virtual_transport("g-pro-x-superlight-2")
            .ok_or("missing SL2 virtual transport")?;
        let slot = tx.responder().slot(0x01).ok_or("missing SL2 slot 0x01")?;
        (
            slot.last_dpi_write_payload.clone(),
            slot.polling.as_ref().map(|p| p.current_rate),
        )
    };
    let restored_bytes = restored_dpi_payload.ok_or("missing 0x2202 restore payload")?;
    ctx.check(
        u16::from_be_bytes([restored_bytes[1], restored_bytes[2]]) == baseline_dpi.x,
        "restore-on-exit did not restore baseline DPI",
    )?;
    ctx.check(
        restored_rate == Some(baseline_rate),
        "restore-on-exit did not restore baseline polling rate",
    )?;

    let ro_tx_before = controller
        .virtual_transport(&ro_device_id)
        .ok_or("missing RO virtual transport")?
        .recorded_exchanges()
        .len();
    let _ = controller.handle_event(ShellEvent::ForegroundAppChanged {
        process_name: Some("ro-game.exe".to_string()),
    });
    let (ro_tx_after, ro_writes, ro_malformed) = {
        let tx = controller
            .virtual_transport(&ro_device_id)
            .ok_or("missing RO virtual transport")?;
        (
            tx.recorded_exchanges().len(),
            tx.responder().total_write_commands,
            tx.responder().malformed_requests_rejected,
        )
    };
    ctx.check(
        ro_tx_after == ro_tx_before && ro_writes == 0,
        "auto-switch rule targeting RO device emitted raw TX frames",
    )?;
    ctx.check(
        ro_malformed == 0,
        "RO device received malformed wire requests",
    )?;

    let sl2_tx = controller
        .virtual_transport("g-pro-x-superlight-2")
        .ok_or("missing SL2 virtual transport")?;
    ctx.count_frames(sl2_tx);
    ctx.check(
        sl2_tx.responder().malformed_requests_rejected == 0,
        "SL2 received malformed wire requests",
    )?;

    let badge = controller.tray_badge_state();
    ctx.check(
        badge.battery_percent == Some(91),
        "expected tray badge battery_percent=91",
    )?;
    ctx.check(
        badge.is_read_only,
        "expected tray badge is_read_only=true with RO headset attached",
    )?;
    let tooltip = format_tray_tooltip(&badge.tooltip);
    ctx.check(
        tooltip.contains("91%"),
        "tray tooltip missing 91% battery reading",
    )?;
    let icon = render_tray_icon_rgba(&badge, 32);
    ctx.check(
        icon.width == 32 && icon.height == 32 && icon.pixels.len() == 32 * 32 * 4,
        "rendered tray badge icon has invalid dimensions",
    )?;
    ctx.check(
        icon.pixels.chunks_exact(4).any(|px| px[3] > 0),
        "rendered tray badge icon is fully transparent",
    )?;

    Ok("SL2 0x2202/0x8061 match, dedup (0 extra TX), restore, RO block (0 TX), store round-trip, 32x32 tray badge verified".into())
}

fn scenario_lot_c_per_key_0x8081_and_cli(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC547),
        0xC300_0001,
    ));
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC545),
        0xC300_0002,
    ));
    let ifaces = bus.enumerate_interfaces();
    ctx.check(ifaces.len() == 2, "expected 2 virtual keyboard interfaces")?;

    let mut rx_kb = VirtualReceiverFirmware::lightspeed_20b();
    rx_kb.attach_slot(0x01, profiles::g915_x_lightspeed_tkl());
    let mut session = DeviceSession::new(
        VirtualHidTransport::open(&ifaces[0], 0x01, rx_kb).map_err(|e| e.to_string())?,
    );
    session.discover().map_err(|e| e.to_string())?;
    let per_key_idx = session
        .features()
        .index_of(FeatureId::PER_KEY_LIGHTING)
        .ok_or("G915 X TKL missing 0x8081 feature")?;

    let accent = RgbColor::new(0x00, 0xE5, 0xFF);
    let base = RgbColor::new(0x10, 0x14, 0x20);
    let override_color = RgbColor::new(0xFF, 0x22, 0x44);
    let brightness = 80u8;
    let mut entries =
        PerKeyLightingFrame::from_preset(PerKeyPreset::FpsWasdZqsd, accent, base, brightness)
            .map_err(|e| e.to_string())?
            .entries;
    entries.push(KeyLedColor {
        key_code: 0x29,
        color: override_color,
    });
    let frame = PerKeyLightingFrame::new(entries, brightness).map_err(|e| e.to_string())?;

    session.transport_mut().clear_recorded_exchanges();
    session
        .set_per_key_lighting(&frame)
        .map_err(|e| e.to_string())?;

    let exchanges = session.transport().recorded_exchanges();
    let per_key_fn_ids: Vec<u8> = exchanges
        .iter()
        .filter(|ex| ex.tx.len() == 20 && ex.tx[2] == per_key_idx)
        .map(|ex| (ex.tx[3] >> 4) & 0x0F)
        .collect();
    ctx.check(
        per_key_fn_ids.contains(&FN_SET_KEYS_BIG),
        "expected fn 0x06 big frame on 0x8081 wire",
    )?;
    ctx.check(
        per_key_fn_ids.contains(&FN_SET_KEYS_SMALL),
        "expected fn 0x01 small frame for singleton ESC override",
    )?;
    ctx.check(
        per_key_fn_ids.last().copied() == Some(FN_COMMIT),
        "expected fn 0x07 commit as final 0x8081 frame",
    )?;

    let rx = session.transport().responder();
    let dev = rx.slot(0x01).ok_or("missing G915 X slot 0x01")?;
    ctx.check(
        dev.lighting_sw_control_active,
        "expected 0x8071 SW control pre-flight",
    )?;
    ctx.check(
        dev.per_key_commit_count == 1,
        "expected exactly 1 per-key commit",
    )?;
    ctx.check(
        rx.total_onboard_flash_writes == 0,
        "0x8081 must emit 0 onboard flash writes",
    )?;
    ctx.check(
        rx.total_set_mode_host_calls == 0,
        "0x8081 must emit 0 setOnboardMode(Host) calls",
    )?;
    ctx.check(
        rx.malformed_requests_rejected == 0,
        "0x8081 emitted malformed wire frames",
    )?;

    let expected_accent = scale_color(accent, brightness);
    let expected_base = scale_color(base, brightness);
    let expected_override = scale_color(override_color, brightness);
    for key in [0x1Au8, 0x04, 0x16, 0x07] {
        ctx.check(
            dev.per_key_leds.get(&key).copied()
                == Some((expected_accent.r, expected_accent.g, expected_accent.b)),
            &format!("WASD/ZQSD key 0x{key:02X} has wrong committed RGB"),
        )?;
    }
    ctx.check(
        dev.per_key_leds.get(&0x29).copied()
            == Some((
                expected_override.r,
                expected_override.g,
                expected_override.b,
            )),
        "override key ESC (0x29) has wrong committed RGB",
    )?;
    ctx.check(
        dev.per_key_leds.get(&0x05).copied()
            == Some((expected_base.r, expected_base.g, expected_base.b)),
        "base key B (0x05) has wrong committed RGB",
    )?;

    let bad_small = hidpp::HidppPacket::new_exact(
        ReportId::Long,
        0x01,
        per_key_idx,
        FN_SET_KEYS_SMALL,
        0x0A,
        &[0x04, 1, 2, 3, 0x00, 9, 9, 9, 0xFF, 0, 0, 0, 0, 0, 0, 0],
    )
    .map_err(|e| e.to_string())?;
    let bad_small_resp = session
        .transport_mut()
        .exchange(&bad_small)
        .map_err(|e| e.to_string())?;
    ctx.check(
        matches!(
            bad_small_resp.check_error(),
            Err(DomainError::Protocol { code: 0x02, .. })
        ),
        "expected error 0x02 for atomic 0x00 key rejection in fn 0x01",
    )?;

    let bad_big = hidpp::HidppPacket::new_exact(
        ReportId::Long,
        0x01,
        per_key_idx,
        FN_SET_KEYS_BIG,
        0x0A,
        &[1, 2, 3, 0x04, 0x05, 0x00, 0xFF, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    )
    .map_err(|e| e.to_string())?;
    let bad_big_resp = session
        .transport_mut()
        .exchange(&bad_big)
        .map_err(|e| e.to_string())?;
    ctx.check(
        matches!(
            bad_big_resp.check_error(),
            Err(DomainError::Protocol { code: 0x02, .. })
        ),
        "expected error 0x02 for atomic 0x00 key rejection in fn 0x06",
    )?;
    ctx.check(
        session
            .transport()
            .responder()
            .slot(0x01)
            .is_some_and(|s| s.per_key_staging.is_empty()),
        "atomic validation failure mutated 0x8081 staging buffer",
    )?;
    ctx.count_frames(session.transport());

    let mut rx_ro = VirtualReceiverFirmware::lightspeed_20b();
    rx_ro.attach_slot(0x01, profiles::g915_tkl());
    let mut ro_session = DeviceSession::new(
        VirtualHidTransport::open(&ifaces[1], 0x01, rx_ro).map_err(|e| e.to_string())?,
    );
    ro_session.discover().map_err(|e| e.to_string())?;
    let forbidden = FeatureId(u16::from_be_bytes([0x00, 208]));
    let _ = ro_session.write_feature_checked(forbidden, ReportId::Short, 0, &[1]);
    ctx.check(
        ro_session.is_read_only(),
        "G915 TKL must latch read-only after forbidden feature attempt",
    )?;
    ro_session.transport_mut().clear_recorded_exchanges();
    let ro_res = ro_session.set_per_key_lighting(&frame);
    ctx.check(
        matches!(ro_res, Err(DomainError::ReadOnlyMode { .. })),
        "read-only G915 TKL must block set_per_key_lighting",
    )?;
    ctx.check(
        ro_session.transport().recorded_exchanges().is_empty()
            && ro_session.transport().responder().total_write_commands == 0,
        "read-only G915 TKL emitted TX on blocked set_per_key_lighting",
    )?;

    let cli_cases: &[&[&str]] = &[
        &["--mock", "list", "--json"],
        &["--mock", "battery", "--json"],
        &["--mock", "set-dpi", "1600", "--json"],
        &["--mock", "set-polling", "4000", "--json"],
        &["--mock", "set-rgb", "static", "#00FF88", "--json"],
        &["--mock", "set-sidetone", "60", "--json"],
        &["--mock", "set-keys", "--preset", "fps", "--json"],
        &[
            "--mock",
            "set-keys",
            "ZQSD=#00FFAA",
            "ESC=#FF2244",
            "--json",
        ],
    ];
    for &argv in cli_cases {
        let out = crate::cli::run_cli_args(argv);
        ctx.check(
            out.exit_code == 0,
            &format!("CLI {argv:?} exited {}: {}", out.exit_code, out.stderr),
        )?;
        let parsed = data::parse_json(&out.stdout)
            .map_err(|e| format!("CLI {argv:?} emitted invalid JSON: {e}"))?;
        ctx.check(
            parsed.get("ok").and_then(data::JsonValue::as_bool) == Some(true),
            &format!("CLI {argv:?} missing ok=true"),
        )?;
    }

    Ok("0x8081 fn 0x06/0x01/0x07 packing, 0x8071 SW control, atomic error 0x02, 0 flash writes, RO 0 TX, and 8 CLI JSON invocations verified".into())
}

fn scenario_lot_b_headset_eq_auto_off_hero2_and_backup_restore(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0x0ABA),
        0xBEEF_0B01,
    ));
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0x0AB5),
        0xBEEF_0B02,
    ));
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC54D),
        0xBEEF_0B03,
    ));
    let ifaces = bus.enumerate_interfaces();

    let mut gprox = profiles::g_pro_x_wireless_headset();
    for (fid, _, ver) in &mut gprox.features {
        if *fid == FeatureId::ADC_MEASUREMENT {
            *ver = 2;
        }
    }
    gprox.features.push((FeatureId::EQUALIZER, 0, 0));
    gprox.equalizer = Some(VirtualEqSpec {
        db_min: -12,
        db_max: 12,
        capabilities: 0x01,
        frequencies_hz: vec![64, 250, 1000, 4000, 16000],
        ram_gains_db: vec![1, 1, 0, -1, -1],
        eeprom_gains_db: vec![0, 0, 0, 0, 0],
        rejected_locations: Vec::new(),
        rejected_persistences: Vec::new(),
    });
    gprox.auto_power_off_minutes = Some(15);

    let mut rx1 = VirtualReceiverFirmware::lightspeed_20b();
    rx1.attach_slot(DIRECT_DEVICE_INDEX, gprox);
    let mut hs_session = DeviceSession::new(
        VirtualHidTransport::open(&ifaces[0], DIRECT_DEVICE_INDEX, rx1)
            .map_err(|e| e.to_string())?,
    );
    hs_session.discover().map_err(|e| e.to_string())?;
    let diag0 = hs_session
        .read_equalizer_diagnostics()
        .map_err(|e| e.to_string())?;
    ctx.check(
        diag0.header.capabilities.stored_as_gains
            && !diag0.header.capabilities.stored_as_coefficients,
        "expected 0x8310 capabilities 0x01",
    )?;
    ctx.check(
        diag0.ram_gains_db == Some(vec![1, 1, 0, -1, -1])
            && diag0.eeprom_gains_db == Some(vec![0, 0, 0, 0, 0]),
        "expected distinct initial RAM vs EEPROM 0x8310 gains",
    )?;
    let eq = hs_session.read_equalizer().map_err(|e| e.to_string())?;
    ctx.check(eq.info.band_count == 5, "expected 5-band 0x8310 EQ")?;
    ctx.check(
        eq.gains_db == vec![1, 1, 0, -1, -1],
        "read_equalizer must prefer active RAM (0x01) over EEPROM (0x00)",
    )?;
    let mut live_eq = eq.clone();
    live_eq.gains_db = vec![3, 2, 1, 0, -1];
    hs_session
        .set_equalizer_live(&live_eq)
        .map_err(|e| e.to_string())?;
    let diag_live = hs_session
        .read_equalizer_diagnostics()
        .map_err(|e| e.to_string())?;
    ctx.check(
        diag_live.ram_gains_db == Some(vec![3, 2, 1, 0, -1])
            && diag_live.eeprom_gains_db == Some(vec![0, 0, 0, 0, 0]),
        "0x00 volatile write must update RAM only",
    )?;
    let mut updated_eq = eq.clone();
    updated_eq.gains_db = vec![-2, 0, 2, 4, 2];
    hs_session
        .set_equalizer(&updated_eq)
        .map_err(|e| e.to_string())?;
    let diag_after = hs_session
        .read_equalizer_diagnostics()
        .map_err(|e| e.to_string())?;
    ctx.check(
        diag_after.ram_gains_db == Some(vec![-2, 0, 2, 4, 2])
            && diag_after.eeprom_gains_db == Some(vec![-2, 0, 2, 4, 2]),
        "0x01 volatile+non-volatile write must update both RAM and EEPROM",
    )?;
    ctx.check(
        hs_session
            .read_auto_power_off()
            .map_err(|e| e.to_string())?
            .as_minutes()
            == 15,
        "expected initial 0x1F20 v2 auto-power-off = 15m",
    )?;
    hs_session
        .set_auto_power_off(AutoPowerOffTimeout::new(30))
        .map_err(|e| e.to_string())?;
    ctx.check(
        hs_session
            .read_auto_power_off()
            .map_err(|e| e.to_string())?
            .as_minutes()
            == 30,
        "expected updated 0x1F20 v2 auto-power-off = 30m",
    )?;
    hs_session
        .set_auto_power_off(AutoPowerOffTimeout::disabled())
        .map_err(|e| e.to_string())?;
    ctx.check(
        hs_session
            .read_auto_power_off()
            .map_err(|e| e.to_string())?
            .is_disabled(),
        "expected 0x1F20 v2 auto-power-off disabled (0m)",
    )?;
    let mut preset_eq = HeadsetEqConfig::flat(eq.info);
    preset_eq.apply_preset(HeadsetEqPreset::FpsFootsteps);
    hs_session
        .set_equalizer(&preset_eq)
        .map_err(|e| e.to_string())?;
    ctx.count_frames(hs_session.transport());

    let mut g733 = profiles::g733_headset();
    for (fid, _, ver) in &mut g733.features {
        if *fid == FeatureId::ADC_MEASUREMENT {
            *ver = 1;
        }
    }
    g733.features.push((FeatureId::EQUALIZER, 0, 0));
    g733.equalizer = Some(VirtualEqSpec {
        db_min: -12,
        db_max: 12,
        capabilities: 0x01,
        frequencies_hz: vec![32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000],
        ram_gains_db: vec![0; 10],
        eeprom_gains_db: vec![0; 10],
        rejected_locations: vec![0x01],
        rejected_persistences: vec![0x01],
    });
    g733.auto_power_off_minutes = Some(15);

    let mut rx2 = VirtualReceiverFirmware::lightspeed_20b();
    rx2.attach_slot(DIRECT_DEVICE_INDEX, g733);
    let mut g733_session = DeviceSession::new(
        VirtualHidTransport::open(&ifaces[1], DIRECT_DEVICE_INDEX, rx2)
            .map_err(|e| e.to_string())?,
    );
    g733_session.discover().map_err(|e| e.to_string())?;
    let eq10 = g733_session.read_equalizer().map_err(|e| e.to_string())?;
    ctx.check(
        eq10.info.band_count == 10 && eq10.info.frequencies_hz[9] == 16000,
        "expected multi-page 10-band 0x8310 EQ on G733 (with 0x01 read fallback to EEPROM)",
    )?;
    let mut eq10_updated = eq10.clone();
    eq10_updated.gains_db = vec![-1, 0, 1, 2, 1, 0, -1, 0, 2, 3];
    g733_session
        .set_equalizer(&eq10_updated)
        .map_err(|e| e.to_string())?;
    let diag10 = g733_session
        .read_equalizer_diagnostics()
        .map_err(|e| e.to_string())?;
    ctx.check(
        diag10.ram_gains_db.is_none()
            && diag10.eeprom_gains_db == Some(vec![-1, 0, 1, 2, 1, 0, -1, 0, 2, 3]),
        "0x8310 write fallback must succeed via 0x00/0x02 when firmware rejects 0x01",
    )?;
    let writes_before = g733_session.transport().responder().total_write_commands;
    let v1_err = g733_session.set_auto_power_off(AutoPowerOffTimeout::new(5));
    ctx.check(
        matches!(v1_err, Err(DomainError::UnsupportedFeature(_))),
        "expected 0x1F20 v1 set_auto_power_off to fail closed",
    )?;
    ctx.check(
        g733_session.transport().responder().total_write_commands == writes_before,
        "0x1F20 v1 fail-closed must emit 0 write TX",
    )?;
    ctx.count_frames(g733_session.transport());

    let mut rx3 = VirtualReceiverFirmware::lightspeed_20b();
    rx3.attach_slot(0x01, profiles::g_pro_x_superlight_2());
    let mut hero2 = DeviceSession::new(
        VirtualHidTransport::open(&ifaces[2], 0x01, rx3).map_err(|e| e.to_string())?,
    );
    hero2.discover().map_err(|e| e.to_string())?;
    let caps = hero2.read_dpi_capabilities().map_err(|e| e.to_string())?;
    ctx.check(
        caps.supports_independent_y && caps.supports_lod,
        "HERO 2 must advertise independent X/Y and LOD",
    )?;
    let stage = DpiStage::new(0, 1600, 1200).map_err(|e| e.to_string())?;
    hero2
        .set_dpi_with_lod(stage, Some(LiftOffDistance::High))
        .map_err(|e| e.to_string())?;
    let dpi_state = hero2.read_dpi_state().map_err(|e| e.to_string())?;
    ctx.check(
        dpi_state.x == 1600 && dpi_state.y == 1200 && dpi_state.lod == 3,
        "HERO 2 0x2202 X/Y+LOD write round-trip mismatch",
    )?;

    let (raw_before, prof_before) = hero2.read_onboard_profile(0).map_err(|e| e.to_string())?;
    let dev_id = hero2.device_info().id.clone();
    let backup = ProfileBackup {
        device_id: dev_id.clone(),
        slot: 0,
        captured_at_epoch_secs: 1_735_230_120,
        profile: prof_before.clone(),
        raw_payload_hex: to_lower_hex(&raw_before),
    };
    let validated = validate_backup_for_restore(&backup, &dev_id).map_err(|e| e.to_string())?;
    let mut store = InMemoryBackupStore::new();
    let safety = hero2
        .write_onboard_profile(&validated, &mut store, 1_735_230_500)
        .map_err(|e| e.to_string())?;
    ctx.check(
        store
            .list_backups(&dev_id)
            .map_err(|e| e.to_string())?
            .len()
            == 1
            && safety.captured_at_epoch_secs == 1_735_230_500,
        "restore must persist pre-restore safety backup",
    )?;
    let (raw_after, _) = hero2.read_onboard_profile(0).map_err(|e| e.to_string())?;
    ctx.check(
        verify_sector_crc(&raw_after),
        "restored sector must maintain valid CRC-16",
    )?;

    let exported = export_profile_to_json(&dev_id, &prof_before);
    let (imp_id, imp_prof) = import_profile_from_json(&exported).map_err(|e| e.to_string())?;
    ctx.check(
        imp_id == dev_id && imp_prof == prof_before,
        "portable JSON profile export/import round-trip mismatch",
    )?;
    ctx.count_frames(hero2.transport());

    let cli_cases: &[&[&str]] = &[
        &["--mock", "get-eq", "--json"],
        &["--mock", "set-eq", "--preset", "fps", "--json"],
        &["--mock", "set-eq", "-2,0,2,4,2", "--json"],
        &["--mock", "set-eq", "--gains", "-3,-1,1,4,3", "--json"],
        &["--mock", "set-auto-off", "30", "--json"],
        &["--mock", "set-auto-off", "never", "--json"],
        &["--mock", "backups", "--json"],
        &[
            "--mock",
            "--device",
            "mouse",
            "restore-backup",
            "--slot",
            "1",
            "--json",
        ],
    ];
    for &argv in cli_cases {
        let out = crate::cli::run_cli_args(argv);
        ctx.check(
            out.exit_code == 0,
            &format!("CLI {argv:?} exited {}: {}", out.exit_code, out.stderr),
        )?;
        let parsed =
            data::parse_json(&out.stdout).map_err(|e| format!("CLI {argv:?} invalid JSON: {e}"))?;
        ctx.check(
            parsed.get("ok").and_then(data::JsonValue::as_bool) == Some(true),
            &format!("CLI {argv:?} missing ok=true"),
        )?;
    }

    Ok("5-band & 10-band 0x8310 EQ, 0x1F20 v2/v1 fail-closed 0 TX, 0x2202 X/Y+LOD, CRC-16 backup restore, JSON round-trip, and 8 Lot B CLI commands verified".into())
}

fn scenario_cross_platform_hid_descriptors_and_x11_protocol(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    const HID_END_COLLECTION: u8 = 192;
    let hidpp_desc: &[u8] = &[
        0x06,
        0x00,
        0xFF, // Usage Page (0xFF00)
        0x09,
        0x02, // Usage (0x02)
        0xA1,
        0x01, // Collection (Application)
        0x85,
        0x11, // Report ID (0x11 Long)
        0x75,
        0x08, // Report Size (8 bits)
        0x95,
        0x13, // Report Count (19 bytes)
        0x81,
        0x00, // Input
        0x95,
        0x13, // Report Count (19 bytes)
        0x91,
        0x00, // Output
        HID_END_COLLECTION,
    ];
    let caps_list = parse_hidpp_report_caps(hidpp_desc).map_err(|e| e.to_string())?;
    let caps = caps_list
        .first()
        .copied()
        .ok_or_else(|| "expected valid HID++ 20B report descriptor caps".to_string())?;
    ctx.check(
        caps.usage_page == 0xFF00
            && caps.usage == 0x0002
            && caps.input_report_len == 20
            && caps.output_report_len == 20,
        "parsed HID report caps mismatch",
    )?;

    let uevent = "HID_ID=0003:0000046D:0000C547\nHID_PHYS=usb-0000:00:14.0-1/input2\nHID_NAME=Logitech USB Receiver\n";
    let meta = parse_hidraw_uevent(uevent)
        .ok_or_else(|| "failed to parse Linux hidraw uevent".to_string())?;
    ctx.check(
        meta.usb_id == UsbId::logitech(0xC547) && meta.bus_type == 0x0003,
        "parsed Linux hidraw uevent mismatch",
    )?;
    let linux_caps = select_linux_hidraw_caps(&caps_list)
        .ok_or_else(|| "expected Linux hidraw selector to accept HID++ descriptor".to_string())?;
    ctx.check(
        linux_caps.output_report_len == 20,
        "Linux hidraw caps length mismatch",
    )?;

    let path = build_iokit_path(UsbId::logitech(0xC547), 0x0011_2233, 0xFF00, 0x0002);
    ctx.check(
        parse_iokit_path(&path) == Some((UsbId::logitech(0xC547), 0x0011_2233, 0xFF00, 0x0002)),
        "macOS IOKit path round-trip mismatch",
    )?;
    let dedup = filter_and_deduplicate_iokit_devices(vec![
        MacOsDeviceProperties {
            usb_id: UsbId::logitech(0xC547),
            location_id: 0x0011_2233,
            caps: HidReportCaps {
                usage_page: 0xFF00,
                usage: 0x0001,
                input_report_len: 7,
                output_report_len: 7,
                feature_report_len: 0,
            },
        },
        MacOsDeviceProperties {
            usb_id: UsbId::logitech(0xC547),
            location_id: 0x0011_2233,
            caps: HidReportCaps {
                usage_page: 0xFF00,
                usage: 0x0002,
                input_report_len: 20,
                output_report_len: 20,
                feature_report_len: 0,
            },
        },
    ]);
    ctx.check(
        dedup.len() == 1
            && dedup[0].caps.output_report_len == 20
            && dedup[0].sibling_short_path.is_some(),
        "macOS IOKit dedup must keep 20B primary with 7B sibling",
    )?;

    let target = parse_display(":0.0").map_err(|e| e.to_string())?;
    ctx.check(
        matches!(target, win32_shell::linux_x11::DisplayTarget::Unix { .. }),
        "expected Unix socket target for :0.0",
    )?;
    let setup = encode_setup_request("MIT-MAGIC-COOKIE-1", &[0xAA; 16]);
    ctx.check(
        setup.len() >= 12 && setup[0] == b'l',
        "invalid X11 setup request header",
    )?;
    let create_win = encode_create_window(0x0020_0001, 0x100, 0, 0, 1040, 680, 24, 0, 0);
    ctx.check(create_win[0] == 1, "invalid X11 CreateWindow opcode")?;
    let mut rx_buf = [0u8; 32];
    rx_buf[0] = 12; // Expose
    ctx.check(
        matches!(decode_event(&rx_buf), X11Event::Expose { .. }),
        "X11 Expose event decode failed",
    )?;
    let mut stream_buf = rx_buf.to_vec();
    ctx.check(
        matches!(try_take_packet(&mut stream_buf), Some(X11Packet::Event(_))),
        "X11 stream packet framing failed",
    )?;
    ctx.check(
        parse_proc_status_vmrss_mb("Name:\tlibreghub\nVmRSS:\t   12288 kB\n")
            .is_some_and(|mb| (mb - 12.0).abs() < 0.01),
        "Linux /proc/self/status VmRSS parser mismatch",
    )?;

    let plist = render_launch_agent_plist("/Applications/LibreGHub.app/Contents/MacOS/libreghub")?;
    ctx.check(
        is_valid_launch_agent_plist(&plist),
        "generated macOS LaunchAgent plist invalid",
    )?;
    let desktop = render_desktop_entry("/usr/local/bin/libreghub")?;
    ctx.check(
        is_valid_desktop_entry(&desktop),
        "generated Linux XDG desktop entry invalid",
    )?;
    ctx.check(
        xdg_autostart_desktop_path(Some("/home/u/.cfg"), Some("/home/u"))
            .is_some_and(|p| p.ends_with("autostart/libreghub.desktop")),
        "XDG autostart path resolution mismatch",
    )?;

    Ok("HID descriptor parser, Linux sysfs uevent, macOS IOKit dedup, X11 wire/framing, VmRSS, and LaunchAgent/.desktop validators verified".into())
}

fn scenario_onboard_buttons_and_macro_bytecode_8100(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    use crate::cli::{execute_cli, parse_args, MockCliBackend, EXIT_OK};

    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC547),
        0xD00D_0017,
    ));
    let iface = &bus.enumerate_interfaces()[0];

    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut session =
        DeviceSession::new(VirtualHidTransport::open(iface, 0x01, rx).map_err(|e| e.to_string())?);
    session.discover().map_err(|e| e.to_string())?;

    let (before_raw, mut profile) = session.read_onboard_profile(0).map_err(|e| e.to_string())?;
    ctx.check(
        verify_sector_crc(&before_raw),
        "initial sector 1 CRC must be valid",
    )?;

    profile.button_mappings = vec![
        ButtonMapping::new(0x0050, ButtonAction::MouseButton(1), false),
        ButtonMapping::new(0x0053, ButtonAction::ConsumerControl(0x00CD), false),
        ButtonMapping::new(0x0056, ButtonAction::DpiShift, false),
        ButtonMapping::new(
            0x0052,
            ButtonAction::KeyCombo {
                modifiers: 0x01,
                usage: 0x06,
            },
            false,
        ),
        ButtonMapping::new(0x0051, ButtonAction::Disabled, false),
    ];

    let mut backups = InMemoryBackupStore::new();
    session
        .write_onboard_profile(&profile, &mut backups, 1_735_231_000)
        .map_err(|e| e.to_string())?;
    let (after_raw, decoded) = session.read_onboard_profile(0).map_err(|e| e.to_string())?;
    ctx.check(
        verify_sector_crc(&after_raw),
        "patched sector 1 CRC must be valid",
    )?;
    ctx.check(
        after_raw[96..after_raw.len() - 2] == before_raw[96..before_raw.len() - 2],
        "untouched sector bytes past offset 96 must be preserved verbatim",
    )?;
    ctx.check(
        decoded
            .button_mappings
            .iter()
            .any(|m| m.control_id == 0x0056 && m.action == ButtonAction::DpiShift),
        "decoded slot 1 must preserve G5 DPI Shift binding",
    )?;
    ctx.check(
        decoded
            .button_mappings
            .iter()
            .any(|m| m.control_id == 0x0053 && m.action == ButtonAction::ConsumerControl(0x00CD)),
        "decoded slot 1 must preserve G4 Play/Pause binding",
    )?;
    ctx.check(
        decoded
            .button_mappings
            .iter()
            .any(|m| m.control_id == 0x0051 && m.action == ButtonAction::Disabled),
        "decoded slot 1 must preserve RMB Disabled binding",
    )?;

    let macro_steps = vec![
        MacroStep::KeyDown(0x04),
        MacroStep::DelayMs(50),
        MacroStep::KeyUp(0x04),
    ];
    let backups_before_macro = backups
        .list_backups(&session.device_info().id)
        .map_err(|e| e.to_string())?
        .len();
    session
        .write_onboard_macro_sector(6, &macro_steps, &mut backups, 1_735_231_010)
        .map_err(|e| e.to_string())?;
    let backups_after_macro = backups
        .list_backups(&session.device_info().id)
        .map_err(|e| e.to_string())?
        .len();
    ctx.check(
        backups_after_macro == backups_before_macro + 1,
        "macro sector write must save pre-write backup",
    )?;
    let read_macro = session.read_onboard_macro(6).map_err(|e| e.to_string())?;
    ctx.check(
        read_macro == macro_steps,
        "macro sector 6 bytecode roundtrip mismatch",
    )?;

    let writes_before_oob = session.transport().responder().total_write_commands;
    let oob_res = session.write_onboard_macro_sector(99, &macro_steps, &mut backups, 1_735_231_020);
    ctx.check(
        matches!(oob_res, Err(DomainError::ReadOnlyMode { .. })),
        "out-of-bounds macro sector must fail closed with ReadOnlyMode",
    )?;
    ctx.check(
        session.transport().responder().total_write_commands == writes_before_oob,
        "rejected out-of-bounds macro write must emit 0 TX",
    )?;

    let mut ro_rx = VirtualReceiverFirmware::lightspeed_20b();
    let mut ro_fw = profiles::g_pro_x_superlight();
    ro_fw.corrupt_onboard_crc = true;
    ro_rx.attach_slot(0x01, ro_fw);
    let mut ro_session = DeviceSession::new(
        VirtualHidTransport::open(iface, 0x01, ro_rx).map_err(|e| e.to_string())?,
    );
    ro_session.discover().map_err(|e| e.to_string())?;
    let ro_res =
        ro_session.write_onboard_macro_sector(6, &macro_steps, &mut backups, 1_735_231_030);
    ctx.check(
        ro_res.is_ok(),
        "erased sector 6 should remain writable independently",
    )?;
    let ro_writes_before = ro_session.transport().responder().total_write_commands;
    let ro_prof_res = ro_session.write_onboard_profile(&profile, &mut backups, 1_735_231_031);
    ctx.check(
        matches!(ro_prof_res, Err(DomainError::ReadOnlyMode { .. })),
        "corrupt sector 1 CRC must fail closed on profile write",
    )?;
    ctx.check(
        ro_session.transport().responder().total_write_commands == ro_writes_before,
        "rejected corrupt-CRC sector 1 write must emit 0 TX",
    )?;
    ctx.count_frames(session.transport());
    ctx.count_frames(ro_session.transport());

    let mut cli_backend = MockCliBackend::new_mock();
    let cli_out = execute_cli(
        &parse_args(&[
            "--device",
            "g-pro-x-lightspeed",
            "set-button",
            "g5",
            "dpi-shift",
            "--macro",
            "key:0x04,delay:50,key-up:0x04",
            "--json",
        ])
        .map_err(|e| e.message)?,
        &mut cli_backend,
    );
    ctx.check(
        cli_out.exit_code == EXIT_OK,
        &format!("CLI set-button failed: {}", cli_out.stdout),
    )?;
    ctx.check(
        cli_out.stdout.contains("\"macro_sector\": 6"),
        "CLI set-button JSON missing macro_sector 6",
    )?;

    Ok("0x8100 buttons (32..96), untouched bytes & CRC-16, macro sector 6 backup/write, OOB/CRC fail-closed 0 TX, CLI set-button".into())
}

fn scenario_gamemode_fn_inversion_and_custom_per_key_themes(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    use crate::cli::{execute_cli, parse_args, MockCliBackend, EXIT_OK};

    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC547),
        0xD00D_0018,
    ));
    let iface = &bus.enumerate_interfaces()[0];

    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g915_x_lightspeed_tkl());
    let mut session =
        DeviceSession::new(VirtualHidTransport::open(iface, 0x01, rx).map_err(|e| e.to_string())?);
    session.discover().map_err(|e| e.to_string())?;

    let gm_win_caps = GameModeConfig::new(0, vec![0xE3, 0x39]).map_err(|e| e.to_string())?;
    session
        .set_game_mode(&gm_win_caps)
        .map_err(|e| e.to_string())?;
    let disabled_after_first = session
        .transport()
        .responder()
        .slot(0x01)
        .expect("slot 1")
        .disabled_key_usages
        .clone();
    ctx.check(
        disabled_after_first == vec![0xE3, 0x39],
        "0x4522 disableKeys must record [0xE3, 0x39]",
    )?;

    let gm_menu = GameModeConfig::from_usages(vec![0x65]).map_err(|e| e.to_string())?;
    session.set_game_mode(&gm_menu).map_err(|e| e.to_string())?;
    let disabled_after_replace = session
        .transport()
        .responder()
        .slot(0x01)
        .expect("slot 1")
        .disabled_key_usages
        .clone();
    ctx.check(
        disabled_after_replace == vec![0x65],
        "0x4522 set_game_mode must call enableAllKeys before disabling replacement set",
    )?;

    let mut mask_fw = profiles::g915_x_lightspeed_tkl();
    mask_fw
        .features
        .retain(|(fid, _, _)| *fid != FeatureId::DISABLE_KEYS_BY_USAGE);
    mask_fw.features.push((FeatureId::DISABLE_KEYS, 0, 0));
    mask_fw.disable_keys_mask_caps = GAME_MODE_WINDOWS;
    let mut mask_rx = VirtualReceiverFirmware::lightspeed_20b();
    mask_rx.attach_slot(0x01, mask_fw);
    let mut mask_session = DeviceSession::new(
        VirtualHidTransport::open(iface, 0x01, mask_rx).map_err(|e| e.to_string())?,
    );
    mask_session.discover().map_err(|e| e.to_string())?;
    let writes_before_bad_mask = mask_session.transport().responder().total_write_commands;
    let bad_mask = GameModeConfig::from_mask(GAME_MODE_CAPS_LOCK).map_err(|e| e.to_string())?;
    ctx.check(
        matches!(
            mask_session.set_game_mode(&bad_mask),
            Err(DomainError::UnsupportedFeature(_))
        ),
        "0x4521 unsupported capability bit must fail closed",
    )?;
    ctx.check(
        mask_session.transport().responder().total_write_commands == writes_before_bad_mask,
        "0x4521 rejected capability bit must emit 0 TX",
    )?;

    session
        .set_fn_inversion(true, Some(1))
        .map_err(|e| e.to_string())?;
    let fn_state = session
        .read_fn_inversion(Some(1))
        .map_err(|e| e.to_string())?;
    ctx.check(
        fn_state.inverted && fn_state.host_index == Some(1),
        "0x40A3 multi-host Fn inversion roundtrip mismatch",
    )?;

    let theme = CustomPerKeyTheme::new(
        "Cobalt".into(),
        vec![
            KeyLedColor::new(0x1A, RgbColor::new(56, 189, 248)).map_err(|e| e.to_string())?,
            KeyLedColor::new(0x04, RgbColor::new(52, 211, 153)).map_err(|e| e.to_string())?,
        ],
    )
    .map_err(|e| e.to_string())?;
    let tmp_path = std::env::temp_dir().join(format!(
        "libreghub-selftest-themes-{}.json",
        std::process::id()
    ));
    let mut store = FilePerKeyThemeStore::new(&tmp_path);
    store
        .upsert_theme(theme.clone())
        .map_err(|e| e.to_string())?;
    let loaded = store.find_theme("cobalt").map_err(|e| e.to_string())?;
    ctx.check(
        loaded.as_ref() == Some(&theme),
        "custom per-key theme JSON roundtrip mismatch",
    )?;
    let frame = loaded
        .expect("theme")
        .to_frame(80)
        .map_err(|e| e.to_string())?;
    let flash_before = session.transport().responder().total_onboard_flash_writes;
    let commits_before = session
        .transport()
        .responder()
        .slot(0x01)
        .expect("slot 1")
        .per_key_commit_count;
    session
        .set_per_key_lighting(&frame)
        .map_err(|e| e.to_string())?;
    ctx.check(
        session.transport().responder().total_onboard_flash_writes == flash_before,
        "0x8081 custom per-key theme must perform 0 onboard flash writes",
    )?;
    let slot1 = session.transport().responder().slot(0x01).expect("slot 1");
    ctx.check(
        slot1.per_key_commit_count > commits_before,
        "0x8081 custom per-key theme must commit at least once to RAM",
    )?;
    let expected_w = scale_color(RgbColor::new(56, 189, 248), 80);
    let expected_a = scale_color(RgbColor::new(52, 211, 153), 80);
    ctx.check(
        slot1.per_key_leds.get(&0x1A).copied() == Some((expected_w.r, expected_w.g, expected_w.b))
            && slot1.per_key_leds.get(&0x04).copied()
                == Some((expected_a.r, expected_a.g, expected_a.b)),
        "0x8081 virtual firmware slot 1 must store painted custom theme colors",
    )?;

    let ro_iface = single_rx_iface(UsbId::logitech(0xC548), 0x8888_0018)?;
    let mut ro_kb_rx = VirtualReceiverFirmware::lightspeed_20b();
    ro_kb_rx.attach_slot(0x01, profiles::g915_x_lightspeed_tkl());
    let mut ro_kb_session = DeviceSession::new(
        VirtualHidTransport::open(&ro_iface, 0x01, ro_kb_rx).map_err(|e| e.to_string())?,
    );
    ro_kb_session.discover().map_err(|e| e.to_string())?;
    ctx.check(
        ro_kb_session.is_read_only(),
        "uncataloged Bolt receiver keyboard must latch read-only",
    )?;
    let ro_frames_before = ro_kb_session.transport().recorded_exchanges().len();
    ctx.check(
        matches!(
            ro_kb_session.set_game_mode(&gm_win_caps),
            Err(DomainError::ReadOnlyMode { .. })
        ),
        "read-only device must reject set_game_mode with ReadOnlyMode",
    )?;
    ctx.check(
        matches!(
            ro_kb_session.set_fn_inversion(true, Some(1)),
            Err(DomainError::ReadOnlyMode { .. })
        ),
        "read-only device must reject set_fn_inversion with ReadOnlyMode",
    )?;
    ctx.check(
        matches!(
            ro_kb_session.set_per_key_lighting(&frame),
            Err(DomainError::ReadOnlyMode { .. })
        ),
        "read-only device must reject set_per_key_lighting with ReadOnlyMode",
    )?;
    ctx.check(
        ro_kb_session.transport().recorded_exchanges().len() == ro_frames_before,
        "read-only rejections must emit 0 TX frames",
    )?;
    ctx.count_frames(session.transport());
    ctx.count_frames(mask_session.transport());
    ctx.count_frames(ro_kb_session.transport());

    let mut cli_backend = MockCliBackend::new_mock();
    cli_backend.set_per_key_theme_store(FilePerKeyThemeStore::new(&tmp_path));
    let gm_cli = execute_cli(
        &parse_args(&[
            "--device",
            "keyboard",
            "set-gamemode",
            "--disable",
            "win,menu",
            "--json",
        ])
        .map_err(|e| e.message)?,
        &mut cli_backend,
    );
    ctx.check(
        gm_cli.exit_code == EXIT_OK,
        &format!("CLI set-gamemode failed: {}", gm_cli.stdout),
    )?;
    let fn_cli = execute_cli(
        &parse_args(&["--device", "keyboard", "set-fn-inversion", "on", "--json"])
            .map_err(|e| e.message)?,
        &mut cli_backend,
    );
    ctx.check(
        fn_cli.exit_code == EXIT_OK,
        &format!("CLI set-fn-inversion failed: {}", fn_cli.stdout),
    )?;
    let save_cli = execute_cli(
        &parse_args(&[
            "--device",
            "keyboard",
            "set-keys",
            "W=#38BDF8",
            "A=#34D399",
            "--save-theme",
            "Arena",
            "--json",
        ])
        .map_err(|e| e.message)?,
        &mut cli_backend,
    );
    ctx.check(
        save_cli.exit_code == EXIT_OK,
        &format!("CLI set-keys --save-theme failed: {}", save_cli.stdout),
    )?;
    let load_cli = execute_cli(
        &parse_args(&[
            "--device", "keyboard", "set-keys", "--theme", "Arena", "--json",
        ])
        .map_err(|e| e.message)?,
        &mut cli_backend,
    );
    ctx.check(
        load_cli.exit_code == EXIT_OK,
        &format!("CLI set-keys --theme failed: {}", load_cli.stdout),
    )?;
    let _ = fs::remove_file(&tmp_path);

    Ok("0x4522 cumulative replace, 0x4521 caps 0 TX guard, 0x40A3 multi-host R/W, custom per-key JSON + 0-flash 0x8081, and CLI verified".into())
}

fn scenario_multi_device_lightsync_sync_and_ro_isolation(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    use crate::cli::{execute_cli, parse_args, SessionCliBackend, EXIT_OK};
    use data::parse_json;
    use data::JsonValue;
    use domain::LightingSyncOutcome;

    let mouse_iface = single_rx_iface(UsbId::logitech(0xC547), 0x8888_0191)?;
    let mut mouse_rx = VirtualReceiverFirmware::lightspeed_20b();
    mouse_rx.attach_slot(0x01, profiles::g502_x_plus_host_mode());
    let mouse_session = DeviceSession::new(
        VirtualHidTransport::open(&mouse_iface, 0x01, mouse_rx).map_err(|e| e.to_string())?,
    );

    let kb_iface = single_rx_iface(UsbId::logitech(0xC547), 0x8888_0192)?;
    let mut kb_rx = VirtualReceiverFirmware::lightspeed_20b();
    kb_rx.attach_slot(0x01, profiles::g915_x_lightspeed_tkl());
    let kb_session = DeviceSession::new(
        VirtualHidTransport::open(&kb_iface, 0x01, kb_rx).map_err(|e| e.to_string())?,
    );

    let ro_iface = single_rx_iface(UsbId::logitech(0xC548), 0x8888_0193)?;
    let mut ro_rx = VirtualReceiverFirmware::lightspeed_20b();
    ro_rx.attach_slot(0x01, profiles::g915_x_lightspeed_tkl());
    let ro_session = DeviceSession::new(
        VirtualHidTransport::open(&ro_iface, 0x01, ro_rx).map_err(|e| e.to_string())?,
    );

    let mut controller = WorkbenchController::new_mock();
    controller.devices.clear();
    controller.selected_device_id = None;
    controller.add_hydrated_virtual_session(mouse_session);
    controller.add_hydrated_virtual_session(kb_session);
    controller.add_hydrated_virtual_session(ro_session);
    ctx.check(
        controller.devices.len() == 3,
        "scenario 19 must mount 3 virtual devices",
    )?;
    let mouse_id = controller.devices[0].summary.id.clone();
    let kb_id = controller.devices[1].summary.id.clone();
    let ro_id = controller.devices[2].summary.id.clone();
    ctx.check(
        controller.devices[2].panel.is_read_only,
        "uncataloged Bolt 0xC548 device must latch read-only",
    )?;

    let desired = LightingConfig::new(
        controller.devices[0].panel.lighting[0].zone_id,
        LightingEffect::Static {
            color: RgbColor::new(56, 189, 248),
        },
        75,
    )
    .map_err(|e| e.to_string())?;
    controller.devices[0].panel.apply_synced_lighting(desired);
    let ro_tx_before = controller
        .virtual_transport(&ro_id)
        .expect("ro transport")
        .recorded_exchanges()
        .len();
    let mouse_flash_before = controller
        .virtual_transport(&mouse_id)
        .expect("mouse transport")
        .responder()
        .total_onboard_flash_writes;
    let kb_flash_before = controller
        .virtual_transport(&kb_id)
        .expect("kb transport")
        .responder()
        .total_onboard_flash_writes;

    let report = controller.sync_lighting_all_devices();
    ctx.check(
        report.synced_count() == 2 && report.skipped_count() == 1 && report.failed_count() == 0,
        "Workbench sync_lighting_all_devices must sync 2 writable RGB devices and skip 1 RO device",
    )?;
    ctx.check(
        matches!(
            report.results[2].outcome,
            LightingSyncOutcome::Skipped { .. }
        ),
        "read-only Bolt device must be reported as skipped",
    )?;
    ctx.check(
        controller
            .virtual_transport(&ro_id)
            .expect("ro transport")
            .recorded_exchanges()
            .len()
            == ro_tx_before,
        "read-only Bolt device must receive 0 TX frames during sync",
    )?;
    ctx.check(
        controller
            .virtual_transport(&mouse_id)
            .expect("mouse transport")
            .responder()
            .total_onboard_flash_writes
            == mouse_flash_before
            && controller
                .virtual_transport(&kb_id)
                .expect("kb transport")
                .responder()
                .total_onboard_flash_writes
                == kb_flash_before,
        "multi-device LIGHTSYNC sync must perform 0 onboard flash writes",
    )?;
    let expected_rgb_params =
        hidpp::codec::lighting::encode_effect_params(&desired).map_err(|e| e.to_string())?;
    let mouse_write = controller
        .virtual_transport(&mouse_id)
        .expect("mouse transport")
        .responder()
        .slot(0x01)
        .expect("mouse slot 1")
        .last_lighting_write
        .clone();
    let kb_write = controller
        .virtual_transport(&kb_id)
        .expect("kb transport")
        .responder()
        .slot(0x01)
        .expect("kb slot 1")
        .last_lighting_write
        .clone();
    ctx.check(
        mouse_write
            .as_deref()
            .is_some_and(|w| w.len() == 13 && w[2..12] == expected_rgb_params && w[12] == 0x00)
            && kb_write
                .as_deref()
                .is_some_and(|w| w.len() == 13 && w[2..12] == expected_rgb_params && w[12] == 0x00),
        "both writable devices must receive exact #38BDF8 @ 75% RAM-only 0x8071 payloads",
    )?;
    ctx.count_frames(controller.virtual_transport(&mouse_id).expect("mouse"));
    ctx.count_frames(controller.virtual_transport(&kb_id).expect("kb"));
    ctx.count_frames(controller.virtual_transport(&ro_id).expect("ro"));

    let cli_mouse_iface = single_rx_iface(UsbId::logitech(0xC547), 0x8888_0194)?;
    let mut cli_mouse_rx = VirtualReceiverFirmware::lightspeed_20b();
    cli_mouse_rx.attach_slot(0x01, profiles::g502_x_plus_host_mode());
    let cli_mouse = DeviceSession::new(
        VirtualHidTransport::open(&cli_mouse_iface, 0x01, cli_mouse_rx)
            .map_err(|e| e.to_string())?,
    );
    let cli_kb_iface = single_rx_iface(UsbId::logitech(0xC547), 0x8888_0195)?;
    let mut cli_kb_rx = VirtualReceiverFirmware::lightspeed_20b();
    cli_kb_rx.attach_slot(0x01, profiles::g915_x_lightspeed_tkl());
    let cli_kb = DeviceSession::new(
        VirtualHidTransport::open(&cli_kb_iface, 0x01, cli_kb_rx).map_err(|e| e.to_string())?,
    );
    let cli_ro_iface = single_rx_iface(UsbId::logitech(0xC548), 0x8888_0196)?;
    let mut cli_ro_rx = VirtualReceiverFirmware::lightspeed_20b();
    cli_ro_rx.attach_slot(0x01, profiles::g915_x_lightspeed_tkl());
    let cli_ro = DeviceSession::new(
        VirtualHidTransport::open(&cli_ro_iface, 0x01, cli_ro_rx).map_err(|e| e.to_string())?,
    );
    let mut cli_backend =
        SessionCliBackend::from_sessions("virtual", vec![cli_mouse, cli_kb, cli_ro]);
    let cli_ro_tx_before = cli_backend
        .session(2)
        .expect("cli_ro session")
        .transport()
        .recorded_exchanges()
        .len();
    let cli_out = execute_cli(
        &parse_args(&[
            "sync-rgb",
            "#38BDF8",
            "--mode",
            "solid",
            "--brightness",
            "75",
            "--json",
        ])
        .map_err(|e| e.message)?,
        &mut cli_backend,
    );
    ctx.check(
        cli_out.exit_code == EXIT_OK,
        &format!("CLI sync-rgb failed: {}", cli_out.stdout),
    )?;
    let parsed = parse_json(&cli_out.stdout).map_err(|e| e.to_string())?;
    ctx.check(
        parsed.get("synced").and_then(JsonValue::as_i64) == Some(2)
            && parsed.get("skipped").and_then(JsonValue::as_i64) == Some(1)
            && parsed.get("failed").and_then(JsonValue::as_i64) == Some(0),
        "CLI sync-rgb JSON must report synced=2, skipped=1, failed=0",
    )?;
    let cli_mouse_write = cli_backend
        .session(0)
        .expect("cli_mouse session")
        .transport()
        .responder()
        .slot(0x01)
        .expect("cli_mouse slot 1")
        .last_lighting_write
        .clone();
    let cli_kb_write = cli_backend
        .session(1)
        .expect("cli_kb session")
        .transport()
        .responder()
        .slot(0x01)
        .expect("cli_kb slot 1")
        .last_lighting_write
        .clone();
    ctx.check(
        cli_mouse_write
            .as_deref()
            .is_some_and(|w| w.len() == 13 && w[2..12] == expected_rgb_params && w[12] == 0x00)
            && cli_kb_write
                .as_deref()
                .is_some_and(|w| w.len() == 13 && w[2..12] == expected_rgb_params && w[12] == 0x00),
        "CLI sync-rgb must write exact #38BDF8 @ 75% RAM-only 0x8071 payloads",
    )?;
    ctx.check(
        cli_backend
            .session(2)
            .expect("cli_ro session")
            .transport()
            .recorded_exchanges()
            .len()
            == cli_ro_tx_before,
        "CLI sync-rgb must send 0 TX frames to cli_ro",
    )?;
    ctx.count_frames(cli_backend.session(0).expect("cli_mouse").transport());
    ctx.count_frames(cli_backend.session(1).expect("cli_kb").transport());
    ctx.count_frames(cli_backend.session(2).expect("cli_ro").transport());

    Ok("multi-device 0x8071 sync (2 synced, 1 Bolt RO skipped, 0 TX on RO, 0 flash writes) and CLI sync-rgb verified".into())
}

struct SimDaemonHost {
    now_ms: u64,
    foreground: Option<String>,
    topology: Option<String>,
    battery_pct: u8,
    charging: domain::ChargingState,
    rescan_count: usize,
    notifications: Vec<(String, String)>,
    last_applied_fg: Option<String>,
    session: DeviceSession<VirtualHidTransport<VirtualReceiverFirmware>>,
}

impl DaemonHost for SimDaemonHost {
    fn now_ms(&mut self) -> u64 {
        self.now_ms
    }

    fn foreground_process(&mut self) -> Option<String> {
        self.foreground.clone()
    }

    fn usb_topology_signature(&mut self) -> Option<String> {
        self.topology.clone()
    }

    fn rescan_devices(&mut self) {
        self.rescan_count += 1;
    }

    fn evaluate_auto_switch(&mut self, foreground_app: Option<&str>) -> bool {
        if foreground_app == Some("valorant.exe")
            && self.last_applied_fg.as_deref() != Some("valorant.exe")
        {
            let dpi_ok = self
                .session
                .set_dpi_with_lod(
                    DpiStage::symmetric(0, 1200).expect("1200 dpi"),
                    Some(LiftOffDistance::Low),
                )
                .is_ok();
            let poll_ok = self.session.set_polling_rate(PollingRate::Hz4000).is_ok();
            if dpi_ok && poll_ok {
                self.last_applied_fg = Some("valorant.exe".to_string());
                return true;
            }
        }
        false
    }

    fn poll_batteries(&mut self) -> Vec<(String, String, domain::BatteryStatus)> {
        vec![(
            "g-pro-x-superlight-2".to_string(),
            "G PRO X SUPERLIGHT 2".to_string(),
            domain::BatteryStatus::new(self.battery_pct, None, self.charging).expect("valid"),
        )]
    }

    fn battery_alert_config(&self) -> domain::BatteryAlertConfig {
        domain::BatteryAlertConfig::new(true, 15)
    }

    fn notify(&mut self, title: &str, body: &str) -> Result<(), String> {
        self.notifications
            .push((title.to_string(), body.to_string()));
        Ok(())
    }
}

fn scenario_headless_daemon_hotplug_and_battery_alert_hysteresis(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    use crate::cli::{execute_cli, parse_args, MockCliBackend, EXIT_OK};
    use data::{parse_json, JsonValue};
    use domain::ChargingState;

    let iface = single_rx_iface(UsbId::logitech(0xC54D), 0x8888_0201)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g_pro_x_superlight_2());
    let mut session =
        DeviceSession::new(VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?);
    session.discover().map_err(|e| e.to_string())?;

    let host = SimDaemonHost {
        now_ms: 0,
        foreground: Some("explorer.exe".to_string()),
        topology: Some("rx-1".to_string()),
        battery_pct: 40,
        charging: ChargingState::Discharging,
        rescan_count: 0,
        notifications: Vec::new(),
        last_applied_fg: None,
        session,
    };
    let mut runner = DaemonRunner::new(host);

    let t0 = runner.tick();
    ctx.check(
        !t0.hotplug_rescan_triggered && !t0.auto_switch_applied && t0.alerts_emitted.is_empty(),
        "initial daemon tick must establish baseline without rescan or alerts",
    )?;
    ctx.check(
        t0.devices_checked == 1,
        "initial daemon tick must check 1 battery device",
    )?;

    runner.host_mut().topology = Some("rx-1,rx-2".to_string());
    runner.host_mut().now_ms = 100;
    let t1 = runner.tick();
    ctx.check(
        !t1.hotplug_rescan_triggered && runner.host().rescan_count == 0,
        "hot-plug change must wait for 400ms debounce before rescanning",
    )?;

    runner.host_mut().now_ms = 300;
    let t2 = runner.tick();
    ctx.check(
        !t2.hotplug_rescan_triggered && runner.host().rescan_count == 0,
        "hot-plug change at +200ms must not trigger early rescan",
    )?;

    runner.host_mut().now_ms = 500;
    runner.host_mut().foreground = Some("valorant.exe".to_string());
    runner.host_mut().battery_pct = 15;
    let t3 = runner.tick();
    ctx.check(
        t3.hotplug_rescan_triggered && runner.host().rescan_count == 1,
        "hot-plug change settled >= 400ms must trigger exactly 1 rescan",
    )?;
    ctx.check(
        t3.auto_switch_applied,
        "matching foreground app must trigger auto-switch",
    )?;
    let slot1 = runner
        .host()
        .session
        .transport()
        .responder()
        .slot(0x01)
        .expect("slot 1");
    ctx.check(
        slot1.dpi.as_ref().expect("dpi").current_x == 1200
            && slot1.polling.as_ref().expect("poll").current_rate == PollingRate::Hz4000,
        "foreground auto-switch must write 0x2202 DPI=1200 and 0x8061 polling=4000Hz",
    )?;
    ctx.check(
        t3.alerts_emitted.len() == 1 && runner.host().notifications.len() == 1,
        "battery drop to 15% must emit exactly 1 alert notification",
    )?;

    runner.host_mut().now_ms = 61_000;
    runner.host_mut().battery_pct = 14;
    let t4 = runner.tick();
    ctx.check(
        t4.alerts_emitted.is_empty() && runner.host().notifications.len() == 1,
        "battery drop to 14% must emit 0 duplicate notifications",
    )?;

    runner.host_mut().now_ms = 122_000;
    runner.host_mut().battery_pct = 20;
    let t5 = runner.tick();
    ctx.check(
        t5.alerts_emitted.is_empty() && runner.host().notifications.len() == 1,
        "battery recovery to 20% must rearm tracker with 0 notifications",
    )?;

    runner.host_mut().now_ms = 183_000;
    runner.host_mut().battery_pct = 12;
    let t6 = runner.tick();
    ctx.check(
        t6.alerts_emitted.len() == 1 && runner.host().notifications.len() == 2,
        "second battery drop to 12% after rearm must emit 1 new alert",
    )?;
    ctx.count_frames(runner.host().session.transport());

    let mut cli_backend = MockCliBackend::new_mock();
    let alert_cli = execute_cli(
        &parse_args(&["set-battery-alert", "15", "--mock", "--json"]).map_err(|e| e.message)?,
        &mut cli_backend,
    );
    ctx.check(
        alert_cli.exit_code == EXIT_OK,
        &format!("CLI set-battery-alert failed: {}", alert_cli.stdout),
    )?;
    let alert_json = parse_json(&alert_cli.stdout).map_err(|e| e.to_string())?;
    ctx.check(
        alert_json
            .get("threshold_percent")
            .and_then(JsonValue::as_i64)
            == Some(15)
            && alert_json.get("enabled").and_then(JsonValue::as_bool) == Some(true)
            && alert_json.get("persisted").and_then(JsonValue::as_bool) == Some(false),
        "CLI set-battery-alert --mock --json must validate without disk write",
    )?;

    let daemon_cli = execute_cli(
        &parse_args(&["daemon", "--once", "--mock", "--json"]).map_err(|e| e.message)?,
        &mut cli_backend,
    );
    ctx.check(
        daemon_cli.exit_code == EXIT_OK,
        &format!("CLI daemon --once failed: {}", daemon_cli.stdout),
    )?;
    let daemon_json = parse_json(&daemon_cli.stdout).map_err(|e| e.to_string())?;
    ctx.check(
        daemon_json.get("command").and_then(JsonValue::as_str) == Some("daemon")
            && daemon_json
                .get("devices_checked")
                .and_then(JsonValue::as_i64)
                == Some(3),
        "CLI daemon --once --mock --json must check all 3 mock battery devices",
    )?;

    Ok("headless daemon 400ms debounce, 0x2202/0x8061 auto-switch, battery alert hysteresis (15->14->20->12), and CLI verified".into())
}

fn scenario_anonymized_bug_report_and_opt_in_update_check(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    use crate::bug_report::{
        collect_bug_report_from_session, format_bug_report_json, format_bug_report_markdown,
    };
    use crate::cli::{parse_args, run_check_update_with, run_cli_args, EXIT_OK, EXIT_RUNTIME};
    use crate::update_check::{current_package_version, MockUpdateChecker, UpdateChecker};
    use data::{parse_json, JsonValue};
    use domain::{validate_release_url, BugReport, SemVer, UpdateStatus};

    let mut bus = VirtualHidBus::new();
    bus.add_device(VirtualUsbDevice::split_lightspeed_collections(
        UsbId::logitech(0xC547),
        0xCAFE_0021,
    ));
    let iface = &bus.enumerate_interfaces()[0];

    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut session =
        DeviceSession::new(VirtualHidTransport::open(iface, 0x01, rx).map_err(|e| e.to_string())?);

    let hostile_secrets = ["alice_secret", "workstation-42", "DEADBEEF", "XYZ98765"];
    let mut dev = collect_bug_report_from_session(
        &mut session,
        r"046d:c547 C:\Users\alice_secret\dev /home/alice_secret/hid SN:XYZ98765",
        &hostile_secrets,
    );
    ctx.count_frames(session.transport());
    ctx.check(
        session.transport().responder().total_write_commands == 0,
        "bug report collection must emit 0 write TX",
    )?;
    ctx.check(
        session.transport().responder().malformed_requests_rejected == 0,
        "bug report collection must emit 0 malformed frames",
    )?;
    dev.error = Some("unit_id=DEADBEEF hostname=workstation-42".into());

    let report = BugReport {
        libreghub_version: env!("CARGO_PKG_VERSION").into(),
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        mode: "virtual".into(),
        read_only: true,
        interfaces_found: 1,
        devices: vec![dev],
        notes: vec!["No write commands were sent.".into()],
    }
    .redacted(&hostile_secrets);

    let markdown = format_bug_report_markdown(&report);
    let json_text = format_bug_report_json(&report);
    for forbidden in [
        "deadbeef",
        "alice_secret",
        "workstation-42",
        "xyz98765",
        "c:\\users\\alice",
    ] {
        ctx.check(
            !markdown.to_ascii_lowercase().contains(forbidden)
                && !json_text.to_ascii_lowercase().contains(forbidden),
            &format!("bug report leaked forbidden value '{forbidden}'"),
        )?;
    }

    let json_start = markdown
        .find("```json\n")
        .ok_or_else(|| "missing fenced json block in markdown report".to_string())?
        + "```json\n".len();
    let json_end = markdown[json_start..]
        .find("```")
        .ok_or_else(|| "unterminated fenced json block in markdown report".to_string())?
        + json_start;
    let embedded = parse_json(&markdown[json_start..json_end]).map_err(|e| e.to_string())?;
    ctx.check(
        embedded
            .get("libreghub_version")
            .and_then(JsonValue::as_str)
            == Some(env!("CARGO_PKG_VERSION"))
            && embedded.get("read_only").and_then(JsonValue::as_bool) == Some(true),
        "embedded bug report JSON must report CARGO_PKG_VERSION and read_only=true",
    )?;
    let devices_arr = embedded
        .get("devices")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| "missing devices array in embedded JSON".to_string())?;
    ctx.check(
        devices_arr.len() == 1
            && devices_arr[0]
                .get("features")
                .and_then(JsonValue::as_array)
                .is_some_and(|f| !f.is_empty())
            && devices_arr[0]
                .get("onboard_description")
                .and_then(|o| o.get("macro_format_id"))
                .and_then(JsonValue::as_i64)
                == Some(1)
            && devices_arr[0]
                .get("onboard_description")
                .and_then(|o| o.get("button_count"))
                .and_then(JsonValue::as_i64)
                == Some(5),
        "embedded bug report JSON must include 0x0001 feature table and 0x8100 onboard descriptor",
    )?;

    let v050 = SemVer::parse("0.5.0").map_err(|e| e.to_string())?;
    let v060_rc1 = SemVer::parse("0.6.0-rc.1").map_err(|e| e.to_string())?;
    let v060 = SemVer::parse("v0.6.0").map_err(|e| e.to_string())?;
    ctx.check(
        v050 < v060_rc1 && v060_rc1 < v060,
        "SemVer ordering must satisfy 0.5.0 < 0.6.0-rc.1 < 0.6.0",
    )?;

    ctx.check(
        validate_release_url("https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0").is_ok(),
        "pinned GitHub release URL must pass origin guard",
    )?;
    for spoofed in [
        "https://evil.example/mosmb/LibreGHub/releases/tag/v0.6.0",
        "http://github.com/mosmb/LibreGHub/releases/tag/v0.6.0",
        "https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0?x=1",
        "https://github.com/mosmb/LibreGHub/releases/tag/../other",
    ] {
        ctx.check(
            validate_release_url(spoofed).is_err(),
            &format!("origin guard must reject spoofed URL '{spoofed}'"),
        )?;
    }

    let cli_mock = run_cli_args(&["check-update", "--mock", "--json"]);
    ctx.check(
        cli_mock.exit_code == EXIT_OK,
        &format!("check-update --mock --json failed: {}", cli_mock.stdout),
    )?;
    let mock_json = parse_json(&cli_mock.stdout).map_err(|e| e.to_string())?;
    ctx.check(
        mock_json.get("ok").and_then(JsonValue::as_bool) == Some(true)
            && mock_json.get("mode").and_then(JsonValue::as_str) == Some("mock")
            && mock_json.get("current").and_then(JsonValue::as_str)
                == Some(env!("CARGO_PKG_VERSION")),
        "check-update --mock --json must succeed offline and report CARGO_PKG_VERSION",
    )?;

    let opts = parse_args(&["check-update", "--mock", "--json"]).map_err(|e| e.message)?;
    let avail_checker = MockUpdateChecker::update_available(
        "v99.0.0",
        "https://github.com/mosmb/LibreGHub/releases/tag/v99.0.0",
    );
    let avail_out = run_check_update_with(&opts, &avail_checker);
    let avail_json = parse_json(&avail_out.stdout).map_err(|e| e.to_string())?;
    ctx.check(
        avail_out.exit_code == EXIT_OK
            && avail_json
                .get("update_available")
                .and_then(JsonValue::as_bool)
                == Some(true)
            && avail_json.get("latest").and_then(JsonValue::as_str) == Some("99.0.0"),
        "injected UpdateChecker must report update_available=true offline",
    )?;

    let spoof_checker = MockUpdateChecker::update_available(
        "v99.0.0",
        "https://evil.example/mosmb/LibreGHub/releases/tag/v99.0.0",
    );
    let spoof_out = run_check_update_with(&opts, &spoof_checker);
    ctx.check(
        spoof_out.exit_code == EXIT_RUNTIME,
        "spoofed release html_url must fail with EXIT_RUNTIME",
    )?;
    ctx.check(
        matches!(
            spoof_checker.check_latest(&current_package_version()),
            UpdateStatus::CheckFailed { .. }
        ),
        "spoofed release html_url must yield UpdateStatus::CheckFailed",
    )?;

    Ok("read-only bug report (0 write TX, unitId/PII redacted), SemVer ordering, origin guard, and offline check-update CLI verified".into())
}

struct FaultInjectingResponder {
    inner: VirtualReceiverFirmware,
    fail_on_write_chunk: Option<usize>,
    write_chunks_seen: usize,
    fn6_seen: usize,
    fn7_seen: usize,
    fn8_seen: usize,
    corrupt_readback_once: bool,
    corrupt_readback_always: bool,
    corrupt_sector_on_abort: bool,
    injected_error_code: Option<(u8, u8)>,
    inject_errors_remaining: usize,
    unsolicited_queue: Vec<RawWireFrame>,
}

impl FaultInjectingResponder {
    fn new(inner: VirtualReceiverFirmware) -> Self {
        Self {
            inner,
            fail_on_write_chunk: None,
            write_chunks_seen: 0,
            fn6_seen: 0,
            fn7_seen: 0,
            fn8_seen: 0,
            corrupt_readback_once: false,
            corrupt_readback_always: false,
            corrupt_sector_on_abort: false,
            injected_error_code: None,
            inject_errors_remaining: 0,
            unsolicited_queue: Vec::new(),
        }
    }
}

impl hid_windows::VirtualHidResponder for FaultInjectingResponder {
    fn handle_output_report(
        &mut self,
        output_bytes: &[u8],
    ) -> Result<Vec<RawWireFrame>, DomainError> {
        let dev_idx = output_bytes.get(1).copied().unwrap_or(0);
        let feat_idx = output_bytes.get(2).copied().unwrap_or(0);
        let fn_sw = output_bytes.get(3).copied().unwrap_or(0);
        let fn_id = (fn_sw >> 4) & 0x0F;

        if self.inject_errors_remaining > 0 {
            if let Some((marker, code)) = self.injected_error_code {
                self.inject_errors_remaining -= 1;
                let mut err_frame = vec![0u8; 20];
                err_frame[0] = ReportId::Long.as_byte();
                err_frame[1] = dev_idx;
                err_frame[2] = marker;
                err_frame[3] = feat_idx;
                err_frame[4] = fn_sw;
                err_frame[5] = code;
                let mut out = Vec::new();
                if !self.unsolicited_queue.is_empty() {
                    out.append(&mut self.unsolicited_queue);
                }
                out.push(RawWireFrame::primary(err_frame));
                return Ok(out);
            }
        }

        let onboard_idx = self
            .inner
            .slot(dev_idx)
            .and_then(|d| {
                d.features
                    .iter()
                    .position(|(fid, _, _)| *fid == FeatureId::ONBOARD_PROFILES)
            })
            .map(|pos| (pos + 1) as u8);

        if Some(feat_idx) == onboard_idx {
            match fn_id {
                0x06 => self.fn6_seen += 1,
                0x07 => {
                    self.fn7_seen += 1;
                    self.write_chunks_seen += 1;
                    if self.fail_on_write_chunk == Some(self.write_chunks_seen) {
                        return Err(DomainError::Transport(
                            "simulated mid-sector flash write timeout".into(),
                        ));
                    }
                }
                0x08 => {
                    self.fn8_seen += 1;
                    if self.corrupt_sector_on_abort {
                        if let Some(dev) = self.inner.slot_mut(dev_idx) {
                            if let Some(ob) = dev.onboard.as_mut() {
                                if let Some(sec) = ob.sectors.get_mut(&1) {
                                    sec[0] ^= 0xAA;
                                }
                            }
                            dev.pending_write_addr = None;
                        }
                        return Ok(vec![RawWireFrame::primary(vec![
                            ReportId::Long.as_byte(),
                            dev_idx,
                            feat_idx,
                            fn_sw,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                            0,
                        ])]);
                    }
                }
                _ => {}
            }
        }

        let mut frames = self.inner.handle_output_report(output_bytes)?;
        if Some(feat_idx) == onboard_idx && fn_id == 0x05 && self.fn8_seen > 0 {
            let corrupt =
                self.corrupt_readback_always || (self.corrupt_readback_once && self.fn8_seen == 1);
            if corrupt {
                if let Some(last) = frames.last_mut() {
                    if last.bytes.len() > 4 {
                        last.bytes[4] ^= 0xFF;
                    }
                }
            }
        }
        if !self.unsolicited_queue.is_empty() {
            let mut merged = std::mem::take(&mut self.unsolicited_queue);
            merged.extend(frames);
            frames = merged;
        }
        Ok(frames)
    }
}

fn scenario_antibrick_non_idempotent_flash_write_abort(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0xAB01_0001)?;

    let mut rx_a = VirtualReceiverFirmware::lightspeed_20b();
    rx_a.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut fault_a = FaultInjectingResponder::new(rx_a);
    fault_a.fail_on_write_chunk = Some(3);
    fault_a.corrupt_sector_on_abort = false;

    let mut session_a = DeviceSession::new(
        VirtualHidTransport::open(&iface, 0x01, fault_a).map_err(|e| e.to_string())?,
    );
    session_a.discover().map_err(|e| e.to_string())?;
    let mut backups_a = InMemoryBackupStore::new();
    let mut profile = OnboardProfile::new(0, "AbortTest".into());
    profile.polling_rate = Some(PollingRate::Hz500);
    let err_a = session_a.write_onboard_profile(&profile, &mut backups_a, 1_700_001_000);
    ctx.check(err_a.is_err(), "mid-write timeout must return error")?;
    let resp_a = session_a.transport().responder();
    ctx.check(
        resp_a.fn6_seen == 1,
        &format!("expected exactly 1 fn 6 begin, got {}", resp_a.fn6_seen),
    )?;
    ctx.check(
        resp_a.fn7_seen == 3,
        &format!(
            "expected zero retries on failed chunk 3 (fn7_seen=3), got {}",
            resp_a.fn7_seen
        ),
    )?;
    ctx.check(
        resp_a.fn8_seen == 1,
        &format!("expected 1 best-effort fn 8 abort, got {}", resp_a.fn8_seen),
    )?;
    ctx.check(
        !session_a.is_read_only(),
        "clean abort with intact readback must not latch read-only",
    )?;
    ctx.count_frames(session_a.transport());

    let mut rx_b = VirtualReceiverFirmware::lightspeed_20b();
    rx_b.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut fault_b = FaultInjectingResponder::new(rx_b);
    fault_b.fail_on_write_chunk = Some(2);
    fault_b.corrupt_sector_on_abort = true;
    let mut session_b = DeviceSession::new(
        VirtualHidTransport::open(&iface, 0x01, fault_b).map_err(|e| e.to_string())?,
    );
    session_b.discover().map_err(|e| e.to_string())?;
    let mut backups_b = InMemoryBackupStore::new();
    let _ = session_b.write_onboard_profile(&profile, &mut backups_b, 1_700_001_001);
    ctx.check(
        session_b.is_read_only(),
        "corrupted sector after abort must latch session read-only",
    )?;
    let tx_before_ro = session_b.transport().recorded_exchanges().len();
    let follow_up = session_b.set_polling_rate(PollingRate::Hz1000);
    ctx.check(
        matches!(follow_up, Err(DomainError::ReadOnlyMode { .. }))
            && session_b.transport().recorded_exchanges().len() == tx_before_ro,
        "latched read-only session must emit 0 TX",
    )?;
    ctx.count_frames(session_b.transport());

    Ok("non-idempotent 0x8100 timeout aborted after 1 attempt with 0 chunk retries and 1 best-effort fn 8".into())
}

fn scenario_antibrick_post_write_readback_rollback(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0xAB01_0002)?;
    let mut profile = OnboardProfile::new(0, "RollbackTest".into());
    profile.polling_rate = Some(PollingRate::Hz500);

    let mut rx_a = VirtualReceiverFirmware::lightspeed_20b();
    rx_a.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut fault_a = FaultInjectingResponder::new(rx_a);
    fault_a.corrupt_readback_once = true;
    let mut session_a = DeviceSession::new(
        VirtualHidTransport::open(&iface, 0x01, fault_a).map_err(|e| e.to_string())?,
    );
    session_a.discover().map_err(|e| e.to_string())?;
    let (original_sector, _) = session_a
        .read_onboard_profile(0)
        .map_err(|e| e.to_string())?;
    let mut backups_a = InMemoryBackupStore::new();
    let err_a = session_a.write_onboard_profile(&profile, &mut backups_a, 1_700_002_000);
    ctx.check(err_a.is_err(), "readback mismatch must return error")?;
    ctx.check(
        session_a.transport().responder().fn6_seen == 2
            && session_a.transport().responder().fn8_seen == 2,
        "expected exactly 1 write + 1 automatic rollback write",
    )?;
    ctx.check(
        !session_a.is_read_only(),
        "verified rollback should not latch session read-only",
    )?;
    let (after_rollback, _) = session_a
        .read_onboard_profile(0)
        .map_err(|e| e.to_string())?;
    ctx.check(
        after_rollback == original_sector,
        "rollback did not restore original sector bytes",
    )?;
    ctx.count_frames(session_a.transport());

    let mut rx_b = VirtualReceiverFirmware::lightspeed_20b();
    rx_b.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut fault_b = FaultInjectingResponder::new(rx_b);
    fault_b.corrupt_readback_always = true;
    let mut session_b = DeviceSession::new(
        VirtualHidTransport::open(&iface, 0x01, fault_b).map_err(|e| e.to_string())?,
    );
    session_b.discover().map_err(|e| e.to_string())?;
    let mut backups_b = InMemoryBackupStore::new();
    let err_b = session_b.write_onboard_profile(&profile, &mut backups_b, 1_700_002_001);
    ctx.check(err_b.is_err(), "double readback mismatch must return error")?;
    ctx.check(
        session_b.is_read_only(),
        "failed rollback verification must latch session read-only",
    )?;
    let tx_before_ro = session_b.transport().recorded_exchanges().len();
    let blocked = session_b.set_polling_rate(PollingRate::Hz1000);
    ctx.check(
        matches!(blocked, Err(DomainError::ReadOnlyMode { .. }))
            && session_b.transport().recorded_exchanges().len() == tx_before_ro,
        "read-only latch after rollback failure must emit 0 TX",
    )?;
    ctx.count_frames(session_b.transport());

    Ok("post-write readback mismatch triggered 1-shot rollback recovery and latched read-only on double failure".into())
}

fn scenario_antibrick_wire_sector0_and_rom_block(ctx: &mut ScenarioCtx) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0xAB01_0003)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut session =
        DeviceSession::new(VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?);
    session.discover().map_err(|e| e.to_string())?;
    let tx_before = session.transport().recorded_exchanges().len();

    for forbidden_sector in [0u16, 256, 257, 65535] {
        let res = hidpp::codec::onboard_profiles::encode_memory_addr_write(
            0x01,
            0x08,
            forbidden_sector,
            0,
            256,
        );
        ctx.check(
            matches!(res, Err(DomainError::ReadOnlyMode { .. })),
            &format!("wire encoder must block sector {forbidden_sector}"),
        )?;
    }

    ctx.check(
        session.transport().recorded_exchanges().len() == tx_before
            && session.transport().responder().total_onboard_flash_writes == 0,
        "sector-0 and ROM blocks must emit 0 TX",
    )?;
    ctx.count_frames(session.transport());
    Ok(
        "wire-level encode_memory_addr_write blocked sector 0 and ROM sectors >= 256 with 0 TX"
            .into(),
    )
}

fn scenario_antibrick_eng_hidden_obsolete_and_forbidden_ranges(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0xAB01_0004)?;

    for flag in [
        hidpp::feature_entry::FEATURE_FLAG_ENG_HIDDEN,
        hidpp::feature_entry::FEATURE_FLAG_OBSOLETE,
    ] {
        let mut rx = VirtualReceiverFirmware::lightspeed_20b();
        let mut fw = profiles::g_pro_x_superlight();
        for (fid, flags, _) in &mut fw.features {
            if *fid == FeatureId::REPORT_RATE {
                *flags |= flag;
            }
        }
        rx.attach_slot(0x01, fw);
        let mut session = DeviceSession::new(
            VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?,
        );
        session.discover().map_err(|e| e.to_string())?;
        let tx_before = session.transport().recorded_exchanges().len();
        let err = session.set_polling_rate(PollingRate::Hz500);
        ctx.check(
            matches!(err, Err(DomainError::ReadOnlyMode { .. })),
            &format!("flag 0x{flag:02X} must reject write with ReadOnlyMode"),
        )?;
        ctx.check(
            session.is_read_only()
                && session.transport().recorded_exchanges().len() == tx_before
                && session.transport().responder().total_write_commands == 0,
            &format!("flag 0x{flag:02X} must latch read-only with 0 TX"),
        )?;
        ctx.count_frames(session.transport());
    }

    let samples = [
        u16::from_be_bytes([0, 192]),
        u16::from_be_bytes([0, 217]),
        u16::from_be_bytes([24, 0]),
        u16::from_be_bytes([24, 255]),
        u16::from_be_bytes([30, 0]),
        u16::from_be_bytes([30, 255]),
    ];
    for raw in samples {
        let fid = FeatureId(raw);
        let mut rx = VirtualReceiverFirmware::lightspeed_20b();
        rx.attach_slot(0x01, profiles::g_pro_x_superlight());
        let mut session = DeviceSession::new(
            VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?,
        );
        session.discover().map_err(|e| e.to_string())?;
        let tx_before = session.transport().recorded_exchanges().len();
        let res = session.write_feature_checked(fid, ReportId::Long, 0, &[0x01]);
        ctx.check(
            matches!(res, Err(DomainError::ReadOnlyMode { .. }))
                && session.is_read_only()
                && session.transport().recorded_exchanges().len() == tx_before
                && session.transport().responder().total_write_commands == 0,
            &format!("forbidden feature {fid} must latch read-only with 0 TX"),
        )?;
        ctx.check(
            hidpp::FeatureSafetyPolicy::is_explicitly_forbidden(fid)
                && !hidpp::FeatureSafetyPolicy::is_readable(fid)
                && !hidpp::FeatureSafetyPolicy::is_writable(fid),
            &format!("FeatureSafetyPolicy must forbid {fid}"),
        )?;
        ctx.count_frames(session.transport());
    }

    Ok("eng_hidden/obsolete feature flags and all forbidden DFU/engineering/hidden/reset ranges blocked with 0 TX".into())
}

fn scenario_antibrick_sleep_wake_and_unsolicited_events(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0xAB01_0005)?;
    let mut rx = VirtualReceiverFirmware::lightspeed_20b();
    rx.attach_slot(0x01, profiles::g_pro_x_superlight());
    let mut fault = FaultInjectingResponder::new(rx);

    let mut wrong_sw = vec![0u8; 20];
    wrong_sw[0] = ReportId::Long.as_byte();
    wrong_sw[1] = 0x01;
    wrong_sw[2] = 0x00;
    wrong_sw[3] = 0x10;
    wrong_sw[4] = 0x99;
    let mut wrong_dev = vec![0u8; 20];
    wrong_dev[0] = ReportId::Long.as_byte();
    wrong_dev[1] = 0x02;
    wrong_dev[2] = 0x00;
    wrong_dev[3] = 0x1A;
    wrong_dev[4] = 0x99;
    let mut wrong_feat = vec![0u8; 20];
    wrong_feat[0] = ReportId::Long.as_byte();
    wrong_feat[1] = 0x01;
    wrong_feat[2] = 0x04;
    wrong_feat[3] = 0x1A;
    wrong_feat[4] = 0x99;
    fault.unsolicited_queue = vec![
        RawWireFrame::primary(wrong_sw),
        RawWireFrame::primary(wrong_dev),
        RawWireFrame::primary(wrong_feat),
    ];
    fault.injected_error_code = Some((hidpp::packet::HIDPP10_ERROR_INDEX, 0x09));
    fault.inject_errors_remaining = 1;

    let mut session = DeviceSession::new(
        VirtualHidTransport::open(&iface, 0x01, fault).map_err(|e| e.to_string())?,
    );
    let ping_req = root::encode_ping(0x01, 0x5A).map_err(|e| e.to_string())?;
    let resp = session
        .transport_mut()
        .exchange(&ping_req)
        .map_err(|e| e.to_string())?;
    let ver = root::decode_ping(&resp, 0x5A).map_err(|e| e.to_string())?;
    ctx.check(
        ver.major == 4 && ver.minor == 2,
        "sleep-wake ping must succeed with real device version, ignoring unsolicited frames",
    )?;
    ctx.check(
        session.transport().total_sleeps_ms() == vec![40],
        "expected [40] ms sleep-wake retry backoff",
    )?;
    ctx.count_frames(session.transport());

    session.discover().map_err(|e| e.to_string())?;
    ctx.check(
        session
            .read_battery()
            .map_err(|e| e.to_string())?
            .percentage
            == 87,
        "session state corrupted after sleep-wake + unsolicited events",
    )?;
    ctx.count_frames(session.transport());

    Ok("sleeping wireless 0x8F/0x09 wake retry recovered while ignoring 3 interleaved unsolicited frames".into())
}

fn scenario_antibrick_ghub_coexistence_busy_backoff(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    let iface = single_rx_iface(UsbId::logitech(0xC547), 0xAB01_0006)?;
    let ping_req = root::encode_ping(0x01, 0x5A).map_err(|e| e.to_string())?;

    for (marker, code, label) in [
        (hidpp::packet::HIDPP10_ERROR_INDEX, 0x09u8, "0x8F/0x09"),
        (hidpp::packet::HIDPP_ERROR_INDEX, 0x0Bu8, "0xFF/0x0B"),
    ] {
        let mut rx = VirtualReceiverFirmware::lightspeed_20b();
        rx.attach_slot(0x01, profiles::g_pro_x_superlight());
        let mut fault = FaultInjectingResponder::new(rx);
        fault.injected_error_code = Some((marker, code));
        fault.inject_errors_remaining = 2;

        let mut transport =
            VirtualHidTransport::open(&iface, 0x01, fault).map_err(|e| e.to_string())?;
        let resp = transport.exchange(&ping_req).map_err(|e| e.to_string())?;
        let ver = root::decode_ping(&resp, 0x5A).map_err(|e| e.to_string())?;
        ctx.check(
            ver.major == 4 && ver.minor == 2,
            &format!("{label} contention failed to recover"),
        )?;
        ctx.check(
            transport.total_sleeps_ms() == vec![40, 80],
            &format!("expected [40, 80] backoff for {label}"),
        )?;

        transport.clear_recorded_exchanges();
        transport.responder_mut().injected_error_code = Some((marker, code));
        transport.responder_mut().inject_errors_remaining = 2;
        let single_resp = transport
            .exchange_non_idempotent(&ping_req)
            .map_err(|e| e.to_string())?;
        ctx.check(
            single_resp.check_error().is_err(),
            &format!("exchange_non_idempotent must not retry {label}"),
        )?;
        ctx.check(
            transport.recorded_exchanges().len() == 1 && transport.total_sleeps_ms().is_empty(),
            &format!("exchange_non_idempotent emitted retries/sleeps for {label}"),
        )?;
        ctx.count_frames(&transport);
    }

    Ok("G HUB coexistence 0x8F/0x09 and 0xFF/0x0B recovered via [40,80] backoff; non-idempotent path used 0 retries".into())
}

fn scenario_parity_extended_lighting_zones(ctx: &mut ScenarioCtx) -> Result<String, String> {
    use domain::{ExtendedLightingEffect, WaveDirection, ZoneLightingConfig};
    use hidpp::MockTransport;

    let mut kb = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    kb.discover().map_err(|e| e.to_string())?;
    let wave = ZoneLightingConfig::new(
        0,
        ExtendedLightingEffect::Wave {
            direction: WaveDirection::RadialOut,
            speed_ms: 1400,
        },
        90,
        None,
    )
    .map_err(|e| e.to_string())?;
    let star = ZoneLightingConfig::new(
        1,
        ExtendedLightingEffect::Starlight {
            color: RgbColor::new(0xFF, 0xF0, 0xBE),
            sky_color: RgbColor::new(0x00, 0x08, 0x20),
            speed_ms: 2100,
        },
        85,
        None,
    )
    .map_err(|e| e.to_string())?;
    let ripple = ZoneLightingConfig::new(
        0,
        ExtendedLightingEffect::Ripple {
            color: RgbColor::new(0x38, 0xBD, 0xF8),
            speed_ms: 900,
        },
        100,
        None,
    )
    .map_err(|e| e.to_string())?;

    kb.set_zone_lighting(&wave).map_err(|e| e.to_string())?;
    kb.set_zone_lighting(&star).map_err(|e| e.to_string())?;
    kb.set_zone_lighting(&ripple).map_err(|e| e.to_string())?;
    ctx.check(
        kb.transport().state().lighting.contains_key(&0)
            && kb.transport().state().lighting.contains_key(&1),
        "expected both lighting zones 0 and 1 written in RAM",
    )?;
    ctx.check(
        kb.transport().state().pending_onboard_write.is_none(),
        "extended lighting must remain RAM-only with zero 0x8100 flash writes",
    )?;
    let bad_zone = ZoneLightingConfig::new(9, wave.effect, 90, None).map_err(|e| e.to_string())?;
    ctx.check(
        matches!(
            kb.set_zone_lighting(&bad_zone),
            Err(DomainError::UnsupportedFeature(_))
        ),
        "unadvertised zone must fail closed",
    )?;
    let stream_mode = ZoneLightingConfig::new(0, ExtendedLightingEffect::ScreenSampler, 100, None)
        .map_err(|e| e.to_string())?;
    ctx.check(
        matches!(
            kb.set_zone_lighting(&stream_mode),
            Err(DomainError::UnsupportedFeature(_))
        ),
        "software-only ScreenSampler must not emit hardware effect writes",
    )?;
    ctx.frames += kb.transport().recorded_requests().len();
    Ok("0x8071 Wave/Starlight/Ripple + multi-zone RAM-only writes passed; unadvertised zone/effect failed closed".into())
}

fn scenario_parity_angle_snapping_2230(ctx: &mut ScenarioCtx) -> Result<String, String> {
    use hidpp::MockTransport;

    let mut mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    mouse.discover().map_err(|e| e.to_string())?;
    ctx.check(
        !mouse.read_angle_snapping().map_err(|e| e.to_string())?,
        "default angle snapping off",
    )?;
    mouse.set_angle_snapping(true).map_err(|e| e.to_string())?;
    ctx.check(
        mouse.read_angle_snapping().map_err(|e| e.to_string())?,
        "angle snapping readback on",
    )?;
    mouse.set_angle_snapping(false).map_err(|e| e.to_string())?;
    ctx.check(
        !mouse.read_angle_snapping().map_err(|e| e.to_string())?,
        "angle snapping readback off",
    )?;

    let mut kb = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    kb.discover().map_err(|e| e.to_string())?;
    ctx.check(
        matches!(
            kb.read_angle_snapping(),
            Err(DomainError::UnsupportedFeature(_))
        ),
        "absent 0x2230 must fail closed",
    )?;

    for flag in [
        hidpp::feature_entry::FEATURE_FLAG_ENG_HIDDEN,
        hidpp::feature_entry::FEATURE_FLAG_OBSOLETE,
    ] {
        let mut rx = VirtualReceiverFirmware::lightspeed_20b();
        let mut fw = profiles::g_pro_x_superlight();
        fw.features.push((FeatureId::ANGLE_SNAPPING, flag, 0));
        rx.attach_slot(0x01, fw);
        let iface = single_rx_iface(UsbId::logitech(0xC547), 0x2230_0000 + u32::from(flag))?;
        let mut flagged = DeviceSession::new(
            VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?,
        );
        flagged.discover().map_err(|e| e.to_string())?;
        let tx_before = flagged.transport().recorded_exchanges().len();
        let res = flagged.set_angle_snapping(true);
        ctx.check(
            matches!(res, Err(DomainError::ReadOnlyMode { .. }))
                && flagged.is_read_only()
                && flagged.transport().recorded_exchanges().len() == tx_before
                && flagged.transport().responder().total_write_commands == 0,
            &format!("0x2230 flag 0x{flag:02X} must fail closed with 0 TX and latch read-only"),
        )?;
        ctx.count_frames(flagged.transport());
    }

    ctx.frames += mouse.transport().recorded_requests().len();
    Ok("0x2230 angle snapping toggled on/off with readback verification, absent fail-closed, and eng_hidden/obsolete 0 TX guards passed".into())
}

fn scenario_parity_smartshift_2110_2111(ctx: &mut ScenarioCtx) -> Result<String, String> {
    use domain::{SmartShiftConfig, SmartShiftMode};
    use hidpp::MockTransport;

    let mut mouse = DeviceSession::new(MockTransport::g_pro_x_lightspeed());
    mouse.discover().map_err(|e| e.to_string())?;
    let free = SmartShiftConfig::new(SmartShiftMode::FreeSpin, 32).map_err(|e| e.to_string())?;
    mouse.set_smart_shift(free).map_err(|e| e.to_string())?;
    ctx.check(
        mouse.read_smart_shift().map_err(|e| e.to_string())? == free,
        "SmartShift 0x2111 free-spin readback mismatch",
    )?;
    let ratchet = SmartShiftConfig::new(SmartShiftMode::Ratchet, 14).map_err(|e| e.to_string())?;
    mouse.set_smart_shift(ratchet).map_err(|e| e.to_string())?;
    ctx.check(
        mouse.read_smart_shift().map_err(|e| e.to_string())? == ratchet,
        "SmartShift 0x2111 ratchet readback mismatch",
    )?;

    let mut v0_mock = MockTransport::g_pro_x_lightspeed();
    for fid in &mut v0_mock.state_mut().features {
        if *fid == FeatureId::SMART_SHIFT_ENHANCED {
            *fid = FeatureId::SMART_SHIFT;
        }
    }
    let mut mouse_v0 = DeviceSession::new(v0_mock);
    mouse_v0.discover().map_err(|e| e.to_string())?;
    let v0_free = SmartShiftConfig::new(SmartShiftMode::FreeSpin, 28).map_err(|e| e.to_string())?;
    mouse_v0
        .set_smart_shift(v0_free)
        .map_err(|e| e.to_string())?;
    ctx.check(
        mouse_v0.read_smart_shift().map_err(|e| e.to_string())? == v0_free,
        "SmartShift 0x2110 free-spin readback mismatch",
    )?;
    let v0_ratchet =
        SmartShiftConfig::new(SmartShiftMode::Ratchet, 12).map_err(|e| e.to_string())?;
    mouse_v0
        .set_smart_shift(v0_ratchet)
        .map_err(|e| e.to_string())?;
    ctx.check(
        mouse_v0.read_smart_shift().map_err(|e| e.to_string())? == v0_ratchet,
        "SmartShift 0x2110 ratchet readback mismatch",
    )?;

    for target in [FeatureId::SMART_SHIFT, FeatureId::SMART_SHIFT_ENHANCED] {
        for flag in [
            hidpp::feature_entry::FEATURE_FLAG_ENG_HIDDEN,
            hidpp::feature_entry::FEATURE_FLAG_OBSOLETE,
        ] {
            let mut rx = VirtualReceiverFirmware::lightspeed_20b();
            let mut fw = profiles::g_pro_x_superlight();
            fw.features.push((target, flag, 0));
            rx.attach_slot(0x01, fw);
            let iface = single_rx_iface(
                UsbId::logitech(0xC547),
                u32::from(target.raw()) * 0x100 + u32::from(flag),
            )?;
            let mut flagged = DeviceSession::new(
                VirtualHidTransport::open(&iface, 0x01, rx).map_err(|e| e.to_string())?,
            );
            flagged.discover().map_err(|e| e.to_string())?;
            let tx_before = flagged.transport().recorded_exchanges().len();
            let res = flagged.set_smart_shift(free);
            ctx.check(
                matches!(res, Err(DomainError::ReadOnlyMode { .. }))
                    && flagged.is_read_only()
                    && flagged.transport().recorded_exchanges().len() == tx_before
                    && flagged.transport().responder().total_write_commands == 0,
                &format!(
                    "{target} flag 0x{flag:02X} must fail closed with 0 TX and latch read-only"
                ),
            )?;
            ctx.count_frames(flagged.transport());
        }
    }

    ctx.frames += mouse.transport().recorded_requests().len();
    ctx.frames += mouse_v0.transport().recorded_requests().len();
    Ok(
        "0x2110 and 0x2111 SmartShift free-spin/ratchet roundtrips + eng_hidden/obsolete 0 TX guards verified"
            .into(),
    )
}

fn scenario_parity_gkey_mkey_8010_8020(ctx: &mut ScenarioCtx) -> Result<String, String> {
    use hidpp::codec::gkey::MkeyBank;
    use hidpp::MockTransport;

    let mut kb = DeviceSession::new(MockTransport::g915_x_lightspeed_tkl());
    kb.discover().map_err(|e| e.to_string())?;
    ctx.check(
        kb.read_gkey_count().map_err(|e| e.to_string())? == 5,
        "expected 5 G-keys",
    )?;
    kb.set_gkey_software_mode(true).map_err(|e| e.to_string())?;
    ctx.check(
        kb.transport().state().gkey_software_mode,
        "G-key software mode enabled",
    )?;
    ctx.check(
        kb.read_mkey_count().map_err(|e| e.to_string())? == 3,
        "expected 3 M-keys",
    )?;
    kb.set_mkey_leds(MkeyBank::M3).map_err(|e| e.to_string())?;
    ctx.check(
        kb.transport().state().mkey_led_mask == MkeyBank::M3.to_led_mask(),
        "M3 bank LED mask mismatch",
    )?;
    ctx.check(
        kb.transport().state().pending_onboard_write.is_none(),
        "0x8010/0x8020 must emit zero flash writes",
    )?;
    ctx.frames += kb.transport().recorded_requests().len();
    Ok(
        "0x8010/0x8020 G-key software mode & M1/M2/M3 bank LEDs verified with 0 flash writes"
            .into(),
    )
}

fn scenario_parity_host_mode_gshift_dpi_and_4mode_macros(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    use crate::host_engine::{ButtonDispatcher, DispatchEvent, MacroScheduler};
    use domain::{
        AssignmentAction, AssignmentBinding, DpiConfig, MacroPlaybackMode, SoftwareMacro,
        SoftwareProfile,
    };

    let mut profile =
        SoftwareProfile::new("host", "g-pro-x-lightspeed", "Host").map_err(|e| e.to_string())?;
    profile.dpi = Some(
        DpiConfig::new(
            1,
            vec![
                DpiStage::symmetric(0, 400).map_err(|e| e.to_string())?,
                DpiStage::symmetric(1, 800).map_err(|e| e.to_string())?,
            ],
        )
        .map_err(|e| e.to_string())?,
    );
    profile.dpi_shift_stage = Some(0);
    profile.primary_assignments = vec![
        AssignmentBinding::new(
            0x0053,
            AssignmentAction::Keystroke {
                modifiers: 0,
                usage: 0x04,
            },
        )
        .map_err(|e| e.to_string())?,
        AssignmentBinding::new(0x0056, AssignmentAction::GShift).map_err(|e| e.to_string())?,
        AssignmentBinding::new(0x00FD, AssignmentAction::DpiShift).map_err(|e| e.to_string())?,
    ];
    profile.gshift_assignments =
        vec![
            AssignmentBinding::new(0x0053, AssignmentAction::MediaControl(0x00E9))
                .map_err(|e| e.to_string())?,
        ];

    let mut disp = ButtonDispatcher::new();
    disp.set_profile(Some(profile));
    let _ = disp.handle_control_event(0x0056, true);
    let press_evt = disp.handle_control_event(0x0053, true);
    ctx.check(
        press_evt
            == vec![DispatchEvent::MediaControl {
                usage: 0x00E9,
                pressed: true,
            }],
        "G-Shift press did not resolve secondary binding",
    )?;
    let _ = disp.handle_control_event(0x0056, false);
    let rel_evt = disp.handle_control_event(0x0053, false);
    ctx.check(
        rel_evt
            == vec![DispatchEvent::MediaControl {
                usage: 0x00E9,
                pressed: false,
            }],
        "releasing G-Shift before button left a stuck key",
    )?;
    ctx.check(
        disp.handle_control_event(0x00FD, true)
            == vec![DispatchEvent::DpiStageChange { stage_index: 0 }]
            && disp.handle_control_event(0x00FD, false)
                == vec![DispatchEvent::DpiStageChange { stage_index: 1 }],
        "DPI Shift hold/restore mismatch",
    )?;

    let mut sched = MacroScheduler::new();
    let m1 = SoftwareMacro::new(
        "m1",
        "Once",
        MacroPlaybackMode::NoRepeat,
        vec![MacroStep::KeyDown(0x04)],
        0,
    )
    .map_err(|e| e.to_string())?;
    let m2 = SoftwareMacro::new(
        "m2",
        "Hold",
        MacroPlaybackMode::RepeatWhileHolding,
        vec![MacroStep::KeyDown(0x05)],
        20,
    )
    .map_err(|e| e.to_string())?;
    let m3 = SoftwareMacro::new(
        "m3",
        "Toggle",
        MacroPlaybackMode::Toggle,
        vec![MacroStep::KeyDown(0x06)],
        20,
    )
    .map_err(|e| e.to_string())?;
    let m4 = SoftwareMacro::new(
        "m4",
        "Seq",
        MacroPlaybackMode::Sequence {
            press: vec![MacroStep::KeyDown(0x07)],
            while_held: vec![MacroStep::KeyDown(0x08)],
            release: vec![MacroStep::KeyUp(0x07)],
        },
        Vec::new(),
        20,
    )
    .map_err(|e| e.to_string())?;
    ctx.check(
        sched.trigger_press(&m1, 0) && sched.poll(0).len() == 1,
        "NoRepeat failed",
    )?;
    ctx.check(
        sched.trigger_press(&m2, 0) && sched.poll(0).len() == 1,
        "Hold failed",
    )?;
    sched.trigger_release("m2", 5);
    ctx.check(
        sched.trigger_press(&m3, 0) && sched.trigger_press(&m3, 5),
        "Toggle cancel failed",
    )?;
    ctx.check(
        sched.trigger_press(&m4, 0) && sched.poll(0).len() == 2,
        "Sequence press failed",
    )?;
    sched.trigger_release("m4", 10);
    ctx.check(sched.poll(10).len() == 1, "Sequence release failed")?;
    Ok(
        "G-Shift (zero stuck keys), DPI Shift hold/restore, and all 4 Software Macro modes passed"
            .into(),
    )
}

fn scenario_parity_dynamic_lightsync_ram_only(ctx: &mut ScenarioCtx) -> Result<String, String> {
    use crate::host_engine::{
        AudioVisualizer, FrameRateLimiter, MultiDeviceSyncAnimator, ScreenSampler, SyncPattern,
        MIN_FRAME_INTERVAL_MS,
    };

    let rgba = vec![
        255, 0, 0, 255, 0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 255, 255,
    ];
    let frame = ScreenSampler::sample_zones(&rgba, 2, 2, 2);
    ctx.check(
        frame == vec![RgbColor::new(255, 0, 0), RgbColor::new(0, 0, 255)],
        "ScreenSampler zone average mismatch",
    )?;
    let viz = AudioVisualizer::render_bands(
        &[0.5, f32::NAN],
        2,
        RgbColor::new(0, 255, 0),
        RgbColor::new(255, 0, 0),
    );
    ctx.check(
        viz[1] == RgbColor::new(0, 0, 0),
        "NaN audio band did not sanitize to black",
    )?;
    let trio = MultiDeviceSyncAnimator::sample_trio(SyncPattern::Wave { speed_ms: 2000 }, 100);
    ctx.check(
        trio.mouse != trio.keyboard,
        "MultiDeviceSyncAnimator phase offset mismatch",
    )?;

    let mut limiter = FrameRateLimiter::default();
    ctx.check(
        limiter.filter_frame("kb", 0, frame.clone()).is_some(),
        "initial frame emitted",
    )?;
    ctx.check(
        limiter.filter_frame("kb", 10, frame.clone()).is_none(),
        "rate-limit suppressed <34ms",
    )?;
    ctx.check(
        limiter
            .filter_frame("kb", MIN_FRAME_INTERVAL_MS + 5, frame)
            .is_none(),
        "unchanged frame suppressed",
    )?;
    ctx.check(
        limiter
            .filter_frame("kb", MIN_FRAME_INTERVAL_MS + 5, viz)
            .is_some(),
        "changed frame emitted after interval",
    )?;
    Ok("ScreenSampler, AudioVisualizer, MultiDeviceSyncAnimator, <=30Hz cap & unchanged-frame skip verified".into())
}

fn scenario_parity_autoswitch_copy_onboard_apo_battery_cli(
    ctx: &mut ScenarioCtx,
) -> Result<String, String> {
    use crate::cli::run_cli_args;

    let tmp_dir =
        std::env::temp_dir().join(format!("libreghub-selftest-apo-{}", std::process::id()));
    let _ = fs::create_dir_all(&tmp_dir);
    let apo_path = tmp_dir.join("broadcaster.txt");
    let apo_arg = apo_path.to_string_lossy().to_string();

    let profiles = run_cli_args(&["--mock", "--json", "profiles"]);
    ctx.check(
        profiles.exit_code == 0 && profiles.stdout.contains("fps-pro"),
        "profiles CLI failed",
    )?;
    let apply = run_cli_args(&["--mock", "--json", "apply-profile", "fps-pro"]);
    let apply_json = data::parse_json(&apply.stdout).map_err(|e| e.to_string())?;
    ctx.check(
        apply.exit_code == 0
            && apply_json
                .get("dpi_applied")
                .and_then(data::JsonValue::as_bool)
                == Some(true)
            && apply_json
                .get("smart_shift_applied")
                .and_then(data::JsonValue::as_bool)
                == Some(true),
        "apply-profile CLI failed",
    )?;
    let copy = run_cli_args(&["--mock", "--json", "copy-to-onboard", "fps-pro", "1"]);
    let copy_json = data::parse_json(&copy.stdout).map_err(|e| e.to_string())?;
    ctx.check(
        copy.exit_code == 0
            && copy_json.get("ok").and_then(data::JsonValue::as_bool) == Some(true)
            && copy_json.get("slot").and_then(data::JsonValue::as_i64) == Some(1)
            && copy_json
                .get("backup_slot")
                .and_then(data::JsonValue::as_i64)
                == Some(1),
        "copy-to-onboard CLI failed",
    )?;
    let apo = run_cli_args(&[
        "--mock",
        "--json",
        "export-apo",
        "broadcaster",
        "--out",
        &apo_arg,
    ]);
    ctx.check(
        apo.exit_code == 0 && apo_path.is_file(),
        "export-apo CLI failed",
    )?;
    let est = run_cli_args(&["--mock", "--json", "battery-estimate"]);
    ctx.check(
        est.exit_code == 0 && est.stdout.contains("estimated_hours"),
        "battery-estimate CLI failed",
    )?;
    let _ = fs::remove_dir_all(&tmp_dir);

    let mut game_prof = domain::SoftwareProfile::new("fps", "g-pro-x-lightspeed", "FPS")
        .map_err(|e| e.to_string())?;
    game_prof.angle_snapping = Some(true);
    let mut default_prof = domain::SoftwareProfile::new("desk", "g-pro-x-lightspeed", "Desk")
        .map_err(|e| e.to_string())?;
    default_prof.is_persistent_default = true;
    default_prof.angle_snapping = Some(false);
    let rule = AppProfileRule::for_software_profile(
        "r-sw",
        "game.exe",
        "Game",
        "g-pro-x-lightspeed",
        "fps",
        true,
    )
    .map_err(|e| e.to_string())?;
    let mut switcher = crate::daemon::SoftwareProfileAutoSwitcher::new(
        AutoSwitchConfig {
            enabled: true,
            restore_default_on_exit: true,
            rules: vec![rule],
        },
        vec![game_prof, default_prof],
        Vec::new(),
    );
    let mut mouse = DeviceSession::new(hidpp::MockTransport::g_pro_x_lightspeed());
    mouse.discover().map_err(|e| e.to_string())?;
    let mut sessions = vec![("g-pro-x-lightspeed".to_string(), mouse)];
    switcher
        .evaluate_and_apply(Some("game.exe"), &mut sessions)
        .map_err(|e| e.to_string())?;
    ctx.check(
        sessions[0]
            .1
            .read_angle_snapping()
            .map_err(|e| e.to_string())?,
        "auto-switch did not apply software profile angle snapping",
    )?;
    switcher
        .evaluate_and_apply(Some("desktop"), &mut sessions)
        .map_err(|e| e.to_string())?;
    ctx.check(
        !sessions[0]
            .1
            .read_angle_snapping()
            .map_err(|e| e.to_string())?,
        "auto-switch exit did not restore default software profile",
    )?;
    ctx.frames += sessions[0].1.transport().recorded_requests().len();
    Ok("Full-payload SoftwareProfile auto-switch + profiles/apply-profile/copy-to-onboard/export-apo/battery-estimate CLI passed".into())
}
