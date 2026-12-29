//! Behavior tests for UI v2 navigation, action categories, color names, and Quick Find state.

use core_designsystem::{ColorPalette, DesignTheme};
use domain::{
    BatteryStatus, ChargingState, ConnectionMode, DeviceCapability, DeviceInfo, DeviceKind,
    LightingConfig, LightingEffect, OnboardProfile, RgbColor, UsbId,
};
use ui::{
    human_color_name, ActionCategory, ControlPanelState, DeviceSummaryView, QuickFindState,
    QuickFindTarget, Route, StudioTab,
};

fn mouse_info(id: &str, supports_profiles: bool) -> DeviceInfo {
    let mut capabilities = vec![DeviceCapability::Dpi, DeviceCapability::PollingRate];
    if supports_profiles {
        capabilities.push(DeviceCapability::OnboardProfiles);
    }
    DeviceInfo {
        id: id.into(),
        name: "Logitech G PRO X LIGHTSPEED".into(),
        kind: DeviceKind::Mouse,
        usb_id: UsbId::logitech(0xC094),
        receiver_ids: vec![UsbId::logitech(0xC547)],
        connection_mode: ConnectionMode::Lightspeed,
        supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
        capabilities,
        read_only_reason: None,
    }
}

fn keyboard_info(id: &str, per_key: bool, game_mode: bool) -> DeviceInfo {
    let mut capabilities = vec![
        DeviceCapability::RgbLighting,
        DeviceCapability::OnboardProfiles,
    ];
    if per_key {
        capabilities.push(DeviceCapability::PerKeyRgb);
    }
    if game_mode {
        capabilities.push(DeviceCapability::GameMode);
    }
    DeviceInfo {
        id: id.into(),
        name: "Logitech G915 X LIGHTSPEED TKL".into(),
        kind: DeviceKind::Keyboard,
        usb_id: UsbId::logitech(0xC359),
        receiver_ids: vec![UsbId::logitech(0xC547)],
        connection_mode: ConnectionMode::Lightspeed,
        supported_connections: vec![
            ConnectionMode::WiredUsb,
            ConnectionMode::Lightspeed,
            ConnectionMode::Bluetooth,
        ],
        capabilities,
        read_only_reason: None,
    }
}

fn headset_info(id: &str, eq: bool, auto_off: bool) -> DeviceInfo {
    let mut capabilities = vec![DeviceCapability::HeadsetSidetone];
    if eq {
        capabilities.push(DeviceCapability::HeadsetEqualizer);
    }
    if auto_off {
        capabilities.push(DeviceCapability::HeadsetAutoPowerOff);
    }
    DeviceInfo {
        id: id.into(),
        name: "Logitech G PRO X".into(),
        kind: DeviceKind::Headset,
        usb_id: UsbId::logitech(0x0AAA),
        receiver_ids: Vec::new(),
        connection_mode: ConnectionMode::WiredUsb,
        supported_connections: vec![ConnectionMode::WiredUsb],
        capabilities,
        read_only_reason: None,
    }
}

#[test]
fn studio_tabs_filter_unsupported_capabilities_per_device_kind() {
    assert_eq!(Route::default(), Route::Home);
    assert_eq!(
        Route::device_studio_for("m1", DeviceKind::Mouse),
        Route::DeviceStudio {
            device_id: "m1".into(),
            tab: StudioTab::MouseSensitivity,
        }
    );
    assert_eq!(
        StudioTab::tabs_for_device(DeviceKind::Mouse, true, false),
        vec![
            StudioTab::MouseSensitivity,
            StudioTab::MouseButtons,
            StudioTab::Profiles,
        ]
    );
    assert_eq!(
        StudioTab::tabs_for_device(DeviceKind::Mouse, false, false),
        vec![StudioTab::MouseSensitivity, StudioTab::MouseButtons]
    );
    assert_eq!(
        StudioTab::tabs_for_device(DeviceKind::Keyboard, true, false),
        vec![
            StudioTab::KeyboardLighting,
            StudioTab::KeyboardKeys,
            StudioTab::Profiles,
        ]
    );
    assert_eq!(
        StudioTab::tabs_for_device(DeviceKind::Headset, false, false),
        vec![StudioTab::HeadsetSound]
    );
    assert_eq!(
        StudioTab::tabs_for_device(DeviceKind::Headset, false, true),
        vec![StudioTab::HeadsetSound, StudioTab::HeadsetPower]
    );
    assert_eq!(StudioTab::KeyboardLighting.label(), "Lighting");
    assert_eq!(StudioTab::HeadsetPower.label(), "Power");
}

#[test]
fn action_categories_match_ordered_picker_pills() {
    assert_eq!(ActionCategory::default(), ActionCategory::Standard);
    let labels: Vec<&str> = ActionCategory::ALL.iter().map(|c| c.label()).collect();
    assert_eq!(
        labels,
        vec![
            "Standard",
            "Mouse",
            "Media",
            "System",
            "Shortcuts",
            "Macros"
        ]
    );
}

#[test]
fn human_color_name_maps_all_nocturne_swatches_and_falls_back_to_custom() {
    for (token, expected) in ColorPalette::LIGHTSYNC_SWATCHES
        .iter()
        .zip(ColorPalette::LIGHTSYNC_SWATCH_NAMES.iter())
    {
        assert_eq!(
            human_color_name(RgbColor::new(token.r, token.g, token.b)),
            *expected
        );
    }
    assert_eq!(human_color_name(RgbColor::new(12, 34, 56)), "Custom");
    let default_panel = ControlPanelState::default();
    assert_eq!(
        default_panel.per_key_paint_color,
        RgbColor::new(127, 212, 255)
    );
    assert_eq!(
        human_color_name(default_panel.per_key_paint_color),
        "Sky Blue"
    );
    let theme = DesignTheme::dark_default();
    let kb_panel = ControlPanelState::from_device(
        &keyboard_info("kb-default", true, false),
        Vec::new(),
        0,
        None,
        None,
        &theme,
    );
    assert_eq!(kb_panel.per_key_paint_color, RgbColor::new(127, 212, 255));
    assert_eq!(human_color_name(kb_panel.per_key_paint_color), "Sky Blue");
}

#[test]
fn quick_find_indexes_only_supported_capabilities_and_filters_by_tokens() {
    let theme = DesignTheme::dark_default();

    let mouse = mouse_info("mouse-1", false);
    let mouse_summary = DeviceSummaryView::from_device(&mouse, None, false, &theme);
    let mut mouse_panel = ControlPanelState::from_device(&mouse, Vec::new(), 0, None, None, &theme);
    mouse_panel.supports_lod = true;

    let kb = keyboard_info("kb-1", false, false);
    let kb_summary = DeviceSummaryView::from_device(&kb, None, false, &theme);
    let mut kb_slot = OnboardProfile::new(0, "Base".into());
    kb_slot.lighting = vec![LightingConfig::new(
        0,
        LightingEffect::Static {
            color: RgbColor::new(127, 212, 255),
        },
        75,
    )
    .unwrap()];
    let kb_panel = ControlPanelState::from_device(&kb, vec![kb_slot], 0, None, None, &theme);

    let hs = headset_info("hs-1", false, false);
    let hs_summary = DeviceSummaryView::from_device(&hs, None, false, &theme);
    let hs_panel = ControlPanelState::from_device(&hs, Vec::new(), 0, None, None, &theme);

    let mut qf = QuickFindState::build_index(&[
        (&mouse_summary, Some(&mouse_panel)),
        (&kb_summary, Some(&kb_panel)),
        (&hs_summary, Some(&hs_panel)),
    ]);

    assert!(qf.items.iter().all(|item| item.target
        != QuickFindTarget::OpenRoute(Route::DeviceStudio {
            device_id: "hs-1".into(),
            tab: StudioTab::HeadsetPower,
        })));
    assert!(qf.items.iter().all(|item| item.target
        != QuickFindTarget::OpenRoute(Route::DeviceStudio {
            device_id: "mouse-1".into(),
            tab: StudioTab::Profiles,
        })));
    assert!(qf
        .items
        .iter()
        .all(|item| !item.title.contains("Paint Keys") && !item.title.contains("Equalizer")));

    qf.set_query_for_test("lod mouse");
    let lod_hits = qf.filtered_items();
    assert_eq!(lod_hits.len(), 1);
    assert_eq!(
        lod_hits[0].target,
        QuickFindTarget::ExpandAdvancedSensor("mouse-1".into())
    );

    qf.clear();
    assert_eq!(qf.selected_index, 0);
    let total = qf.filtered_items().len();
    assert!(total > 5);

    qf.move_selection(-5);
    assert_eq!(qf.selected_index, 0);
    qf.move_selection(2);
    assert_eq!(qf.selected_index, 2);
    qf.move_selection(10_000);
    assert_eq!(qf.selected_index, total - 1);

    for ch in "IMPORT".chars() {
        qf.push_char(ch);
    }
    assert_eq!(qf.selected_index, 0);
    let import_hit = qf.selected_item().expect("import match");
    assert_eq!(import_hit.target, QuickFindTarget::OpenImportModal);

    qf.pop_char();
    assert_eq!(qf.query, "IMPOR");
    assert_eq!(qf.selected_index, 0);

    qf.push_char('!');
    qf.push_char('?');
    assert!(qf.filtered_items().is_empty());
    assert!(qf.selected_item().is_none());
    qf.selected_index = 999;
    assert!(qf.selected_item().is_none());
    qf.move_selection(1);
    assert_eq!(qf.selected_index, 0);

    qf.clear();
    qf.selected_index = 999;
    let last_title = qf.filtered_items().last().unwrap().title.clone();
    assert_eq!(qf.selected_item().unwrap().title, last_title);
}

#[test]
fn quick_find_gates_headset_auto_sleep_copy_on_capability() {
    let theme = DesignTheme::dark_default();
    let battery = Some(BatteryStatus::new(70, None, ChargingState::Discharging).unwrap());

    let hs_no_sleep = headset_info("hs-bat", false, false);
    let hs_no_sleep_summary = DeviceSummaryView::from_device(&hs_no_sleep, battery, false, &theme);
    let hs_no_sleep_panel =
        ControlPanelState::from_device(&hs_no_sleep, Vec::new(), 0, None, None, &theme);

    let mut qf_no_sleep =
        QuickFindState::build_index(&[(&hs_no_sleep_summary, Some(&hs_no_sleep_panel))]);
    let power_item = qf_no_sleep
        .items
        .iter()
        .find(|item| {
            item.target
                == QuickFindTarget::OpenRoute(Route::DeviceStudio {
                    device_id: "hs-bat".into(),
                    tab: StudioTab::HeadsetPower,
                })
        })
        .expect("battery headset should expose Power tab");
    assert_eq!(power_item.title, "Headset Power & Battery");
    qf_no_sleep.set_query_for_test("sleep");
    assert!(qf_no_sleep.filtered_items().is_empty());

    let hs_sleep = headset_info("hs-sleep", false, true);
    let hs_sleep_summary = DeviceSummaryView::from_device(&hs_sleep, battery, false, &theme);
    let hs_sleep_panel =
        ControlPanelState::from_device(&hs_sleep, Vec::new(), 0, None, None, &theme);

    let mut qf_sleep = QuickFindState::build_index(&[(&hs_sleep_summary, Some(&hs_sleep_panel))]);
    qf_sleep.set_query_for_test("auto sleep");
    let hits = qf_sleep.filtered_items();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Headset Auto Sleep & Power");
}

trait QuickFindTestExt {
    fn set_query_for_test(&mut self, query: &str);
}

impl QuickFindTestExt for QuickFindState {
    fn set_query_for_test(&mut self, query: &str) {
        self.clear();
        for ch in query.chars() {
            self.push_char(ch);
        }
    }
}
