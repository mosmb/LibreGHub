//! Built-in catalog of verified Logitech G peripherals.

use domain::{ConnectionMode, DeviceCapability, DeviceInfo, DeviceKind, UsbId};

struct CatalogSpec {
    build: fn() -> DeviceInfo,
    kind: DeviceKind,
    alias_pids: &'static [u16],
    model_ids: &'static [&'static str],
    name_patterns: &'static [&'static str],
    exact_names: &'static [&'static str],
    kind_exact_names: &'static [&'static str],
    compound_all: &'static [&'static str],
    compound_none: &'static [&'static str],
}

impl CatalogSpec {
    fn matches_name(&self, norm: &str, explicit_kind: Option<DeviceKind>) -> bool {
        if self.name_patterns.iter().any(|pat| norm.contains(pat))
            || self.exact_names.contains(&norm)
        {
            return true;
        }
        if explicit_kind == Some(self.kind) && self.kind_exact_names.contains(&norm) {
            return true;
        }
        !self.compound_all.is_empty()
            && self.compound_all.iter().all(|tok| norm.contains(tok))
            && self.compound_none.iter().all(|tok| !norm.contains(tok))
    }
}

const CENTURION_READ_ONLY_REASON: &str =
    "G PRO X 2 uses Centurion transport; staying read-only in V1 pending Centurion support";
const ASTRO_READ_ONLY_REASON: &str =
    "ASTRO A50 X uses Centurion-family transport; staying read-only pending protocol support";

const SPEC_G_PRO_X_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_x_lightspeed,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["4093"],
    name_patterns: &[
        "gproxsuperlight",
        "proxsuperlight",
        "gproxlightspeed",
        "proxlightspeed",
        "gproxwireless",
        "proxwireless",
    ],
    exact_names: &[],
    kind_exact_names: &["logitechgprox", "gprox", "prox"],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G915_X_LIGHTSPEED_TKL: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g915_x_lightspeed_tkl,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &["40B6"],
    name_patterns: &["g915xlightspeedtkl", "g915xtkl"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &["g915x", "tkl"],
    compound_none: &[],
};

const SPEC_G_PRO_X_HEADSET: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_x_headset,
    kind: DeviceKind::Headset,
    alias_pids: &[0x0AA7],
    model_ids: &[],
    name_patterns: &["gproxheadset", "proxheadset"],
    exact_names: &["logitechgprox", "gprox", "prox"],
    kind_exact_names: &[],
    compound_all: &["prox", "headset"],
    compound_none: &["prox2", "superlight"],
};

const SPEC_G_PRO_X_SUPERLIGHT_2_DEX: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_x_superlight_2_dex,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["40BE"],
    name_patterns: &["gproxsuperlight2dex", "proxsuperlight2dex", "superlight2dex"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &["superlight2", "dex"],
    compound_none: &[],
};

const SPEC_G_PRO_2_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_2_lightspeed,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["40B8"],
    name_patterns: &["gpro2lightspeed", "pro2lightspeed"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &["pro2", "lightspeed"],
    compound_none: &["prox", "headset"],
};

const SPEC_G_PRO_X_SUPERLIGHT_2: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_x_superlight_2,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["40A9"],
    name_patterns: &["gproxsuperlight2", "proxsuperlight2", "prox2superlight"],
    exact_names: &[],
    kind_exact_names: &["logitechgprox2", "gprox2", "prox2"],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G_PRO_WIRELESS: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_wireless,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["4079"],
    name_patterns: &["gprowireless", "prowireless"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G502_X_PLUS: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g502_x_plus,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["4099"],
    name_patterns: &["g502xplus"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G502_X_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g502_x_lightspeed,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["409F"],
    name_patterns: &["g502xlightspeed", "g502xwireless"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G502_X: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g502_x,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g502x"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G502_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g502_lightspeed,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["407F"],
    name_patterns: &["g502lightspeed"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G502_HERO: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g502_hero,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g502hero"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G305_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g305_lightspeed,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["4074"],
    name_patterns: &["g305lightspeed", "g305"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G303_SHROUD_EDITION: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g303_shroud_edition,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g303shroudedition", "g303shroud", "g303"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G703_HERO: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g703_hero,
    kind: DeviceKind::Mouse,
    alias_pids: &[0xC087],
    model_ids: &["4086", "4070"],
    name_patterns: &["g703herolightspeed", "g703hero", "g703lightspeed", "g703"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G903_HERO: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g903_hero,
    kind: DeviceKind::Mouse,
    alias_pids: &[0xC086],
    model_ids: &["4087", "4067"],
    name_patterns: &["g903herolightspeed", "g903hero", "g903lightspeed", "g903"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G203_LIGHTSYNC: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g203_lightsync,
    kind: DeviceKind::Mouse,
    alias_pids: &[0xC09D, 0xC084],
    model_ids: &[],
    name_patterns: &["g203lightsync", "g203"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G309_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g309_lightspeed,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["40AD"],
    name_patterns: &["g309lightspeed", "g309"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G604_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g604_lightspeed,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &["4085"],
    name_patterns: &["g604lightspeed", "g604"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G_PRO_HERO: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_hero,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["gprohero", "gprowiredmouse"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G502_PROTEUS_SPECTRUM: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g502_proteus_spectrum,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g502proteusspectrum", "g502proteus"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G402_HYPERION_FURY: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g402_hyperion_fury,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g402hyperionfury", "g402"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G403_HERO: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g403_hero,
    kind: DeviceKind::Mouse,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g403hero", "g403"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G915_X_WIRED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g915_x_wired,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g915xwired"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &["g915x", "wired"],
    compound_none: &["tkl"],
};

const SPEC_G915_X_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g915_x_lightspeed,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &["40B5"],
    name_patterns: &["g915xlightspeed", "g915x"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G915_TKL: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g915_tkl,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &["408E"],
    name_patterns: &["g915tkllightspeed", "g915lightspeedtkl", "g915tkl"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &["g915", "tkl"],
    compound_none: &["g915x"],
};

const SPEC_G915_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g915_lightspeed,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g915lightspeed", "g915"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G515_LIGHTSPEED_TKL: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g515_lightspeed_tkl,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &["40B4"],
    name_patterns: &["g515lightspeedtkl", "g515tkl", "g515"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G815_RGB: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g815_rgb,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g815rgbmechanical", "g815rgb", "g815"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G_PRO_X_TKL: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_x_tkl,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &["40B1"],
    name_patterns: &["gproxtkllightspeed", "gproxtkl", "proxtkl"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &["prox", "tkl"],
    compound_none: &["g915", "superlight"],
};

const SPEC_G_PRO_X_60: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_x_60,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &["40B2"],
    name_patterns: &["gprox60lightspeed", "gprox60", "prox60"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &["prox", "60"],
    compound_none: &["superlight"],
};

const SPEC_G513_CARBON: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g513_carbon,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g513carbon", "g513"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G413_CARBON: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g413_carbon,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g413carbon", "g413"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G213_PRODIGY: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g213_prodigy,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g213prodigy", "g213"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G_PRO_KEYBOARD: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_keyboard,
    kind: DeviceKind::Keyboard,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["gprokeyboard", "gprotenkeyless", "gprotkl"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G733_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g733_lightspeed,
    kind: DeviceKind::Headset,
    alias_pids: &[0x0AFE, 0x0B1F],
    model_ids: &[],
    name_patterns: &["g733lightspeed", "g733"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G535_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g535_lightspeed,
    kind: DeviceKind::Headset,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g535lightspeed", "g535"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G935_WIRELESS: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g935_wireless,
    kind: DeviceKind::Headset,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g935wireless", "g935"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G735_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g735_lightspeed,
    kind: DeviceKind::Headset,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g735lightspeed", "g735"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G435_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g435_lightspeed,
    kind: DeviceKind::Headset,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g435lightspeed", "g435"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G432_WIRED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g432_wired,
    kind: DeviceKind::Headset,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["g432"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_ASTRO_A50_X: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::astro_a50_x,
    kind: DeviceKind::Headset,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["astroa50x", "a50x"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &[],
    compound_none: &[],
};

const SPEC_G_PRO_X_2_LIGHTSPEED: CatalogSpec = CatalogSpec {
    build: DeviceCatalog::g_pro_x_2_lightspeed,
    kind: DeviceKind::Headset,
    alias_pids: &[],
    model_ids: &[],
    name_patterns: &["gprox2lightspeed", "prox2lightspeed", "gprox2", "prox2"],
    exact_names: &[],
    kind_exact_names: &[],
    compound_all: &["prox2", "headset"],
    compound_none: &["superlight"],
};

const CATALOG_SPECS: &[&CatalogSpec] = &[
    &SPEC_G_PRO_X_LIGHTSPEED,
    &SPEC_G915_X_LIGHTSPEED_TKL,
    &SPEC_G_PRO_X_HEADSET,
    &SPEC_G_PRO_X_SUPERLIGHT_2_DEX,
    &SPEC_G_PRO_X_SUPERLIGHT_2,
    &SPEC_G_PRO_2_LIGHTSPEED,
    &SPEC_G_PRO_WIRELESS,
    &SPEC_G_PRO_HERO,
    &SPEC_G502_X_PLUS,
    &SPEC_G502_X_LIGHTSPEED,
    &SPEC_G502_X,
    &SPEC_G502_LIGHTSPEED,
    &SPEC_G502_HERO,
    &SPEC_G502_PROTEUS_SPECTRUM,
    &SPEC_G309_LIGHTSPEED,
    &SPEC_G305_LIGHTSPEED,
    &SPEC_G303_SHROUD_EDITION,
    &SPEC_G604_LIGHTSPEED,
    &SPEC_G703_HERO,
    &SPEC_G903_HERO,
    &SPEC_G203_LIGHTSYNC,
    &SPEC_G403_HERO,
    &SPEC_G402_HYPERION_FURY,
    &SPEC_G915_X_WIRED,
    &SPEC_G915_X_LIGHTSPEED,
    &SPEC_G915_TKL,
    &SPEC_G915_LIGHTSPEED,
    &SPEC_G_PRO_X_TKL,
    &SPEC_G_PRO_X_60,
    &SPEC_G515_LIGHTSPEED_TKL,
    &SPEC_G815_RGB,
    &SPEC_G513_CARBON,
    &SPEC_G413_CARBON,
    &SPEC_G213_PRODIGY,
    &SPEC_G_PRO_KEYBOARD,
    &SPEC_G735_LIGHTSPEED,
    &SPEC_G733_LIGHTSPEED,
    &SPEC_G535_LIGHTSPEED,
    &SPEC_G435_LIGHTSPEED,
    &SPEC_G432_WIRED,
    &SPEC_G935_WIRELESS,
    &SPEC_G_PRO_X_2_LIGHTSPEED,
    &SPEC_ASTRO_A50_X,
];

const NAME_LOOKUP_SPECS: &[&CatalogSpec] = &[
    &SPEC_G_PRO_X_SUPERLIGHT_2_DEX,
    &SPEC_G_PRO_X_SUPERLIGHT_2,
    &SPEC_G_PRO_X_TKL,
    &SPEC_G_PRO_X_60,
    &SPEC_G_PRO_X_2_LIGHTSPEED,
    &SPEC_G_PRO_2_LIGHTSPEED,
    &SPEC_G_PRO_X_HEADSET,
    &SPEC_G_PRO_X_LIGHTSPEED,
    &SPEC_G_PRO_HERO,
    &SPEC_G_PRO_WIRELESS,
    &SPEC_G502_X_PLUS,
    &SPEC_G502_X_LIGHTSPEED,
    &SPEC_G502_X,
    &SPEC_G502_LIGHTSPEED,
    &SPEC_G502_HERO,
    &SPEC_G502_PROTEUS_SPECTRUM,
    &SPEC_G309_LIGHTSPEED,
    &SPEC_G305_LIGHTSPEED,
    &SPEC_G303_SHROUD_EDITION,
    &SPEC_G604_LIGHTSPEED,
    &SPEC_G703_HERO,
    &SPEC_G903_HERO,
    &SPEC_G203_LIGHTSYNC,
    &SPEC_G403_HERO,
    &SPEC_G402_HYPERION_FURY,
    &SPEC_G915_X_LIGHTSPEED_TKL,
    &SPEC_G915_X_WIRED,
    &SPEC_G915_X_LIGHTSPEED,
    &SPEC_G915_TKL,
    &SPEC_G915_LIGHTSPEED,
    &SPEC_G515_LIGHTSPEED_TKL,
    &SPEC_G815_RGB,
    &SPEC_G513_CARBON,
    &SPEC_G413_CARBON,
    &SPEC_G213_PRODIGY,
    &SPEC_G_PRO_KEYBOARD,
    &SPEC_G735_LIGHTSPEED,
    &SPEC_G733_LIGHTSPEED,
    &SPEC_G535_LIGHTSPEED,
    &SPEC_G435_LIGHTSPEED,
    &SPEC_G432_WIRED,
    &SPEC_G935_WIRELESS,
    &SPEC_ASTRO_A50_X,
];

/// Built-in metadata catalog for recognized Logitech G devices.
pub struct DeviceCatalog;

impl DeviceCatalog {
    /// Returns the three priority V1 peripherals.
    #[must_use]
    pub fn priority_v1_devices() -> Vec<DeviceInfo> {
        vec![
            Self::g_pro_x_lightspeed(),
            Self::g915_x_lightspeed_tkl(),
            Self::g_pro_x_headset(),
        ]
    }

    /// Returns all 43 verified Logitech G peripherals (with the 3 priority V1 devices first).
    #[must_use]
    pub fn all_supported_devices() -> Vec<DeviceInfo> {
        CATALOG_SPECS.iter().map(|spec| (spec.build)()).collect()
    }

    /// Returns `true` when the USB ID is a shared Logitech wireless receiver PID (`0xC52B..=0xC54F`).
    #[must_use]
    pub const fn is_shared_receiver_pid(usb_id: UsbId) -> bool {
        usb_id.is_logitech() && usb_id.pid >= 0xC52B && usb_id.pid <= 0xC54F
    }

    /// Looks up a cataloged device by USB VID:PID (matching primary ID, alternate aliases, or receiver IDs).
    ///
    /// Primary and alias USB IDs take precedence over shared receiver IDs.
    #[must_use]
    pub fn find_by_usb_id(usb_id: UsbId) -> Option<DeviceInfo> {
        if !usb_id.is_logitech() {
            return None;
        }
        for spec in CATALOG_SPECS {
            let info = (spec.build)();
            if info.usb_id == usb_id || spec.alias_pids.contains(&usb_id.pid) {
                return Some(info);
            }
        }
        for spec in CATALOG_SPECS {
            let info = (spec.build)();
            if info.receiver_ids.contains(&usb_id) {
                return Some(info);
            }
        }
        None
    }

    /// Looks up a cataloged device by its 4-hex-digit uppercase WPID prefix from `0x0003`.
    #[must_use]
    pub fn find_by_model_id_hex(model_id_hex: &str) -> Option<DeviceInfo> {
        let trimmed = model_id_hex.trim();
        if trimmed.len() < 4 || !trimmed.bytes().take(4).all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let prefix = trimmed[..4].to_ascii_uppercase();
        CATALOG_SPECS.iter().find_map(|spec| {
            if spec.model_ids.contains(&prefix.as_str()) {
                Some((spec.build)())
            } else {
                None
            }
        })
    }

    /// Looks up a cataloged device by marketing name (`0x0005`), ordered most-specific first.
    #[must_use]
    pub fn find_by_name(name: &str) -> Option<DeviceInfo> {
        Self::find_by_name_and_kind(name, None)
    }

    /// Looks up a cataloged device by marketing name (`0x0005`) constrained to an optional [`DeviceKind`].
    #[must_use]
    pub fn find_by_name_and_kind(name: &str, kind: Option<DeviceKind>) -> Option<DeviceInfo> {
        let norm = normalize_name(name);
        if norm.is_empty() {
            return None;
        }
        let effective_kind = kind.or_else(|| {
            if norm.contains("headset") {
                Some(DeviceKind::Headset)
            } else {
                None
            }
        });
        for spec in NAME_LOOKUP_SPECS {
            if let Some(expected) = effective_kind {
                if spec.kind != expected {
                    continue;
                }
            }
            if spec.matches_name(&norm, effective_kind) {
                return Some((spec.build)());
            }
        }
        None
    }

    /// Logitech G PRO X LIGHTSPEED gaming mouse.
    #[must_use]
    pub fn g_pro_x_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-x-lightspeed".to_string(),
            name: "Logitech G PRO X LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC094),
            receiver_ids: vec![UsbId::logitech(0xC547), UsbId::logitech(0xC54D)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_extended_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G PRO X SUPERLIGHT 2 gaming mouse.
    #[must_use]
    pub fn g_pro_x_superlight_2() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-x-superlight-2".to_string(),
            name: "Logitech G PRO X SUPERLIGHT 2".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC09B),
            receiver_ids: vec![UsbId::logitech(0xC54D), UsbId::logitech(0xC547)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_extended_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G PRO Wireless gaming mouse.
    #[must_use]
    pub fn g_pro_wireless() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-wireless".to_string(),
            name: "Logitech G PRO Wireless".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC088),
            receiver_ids: vec![UsbId::logitech(0xC539), UsbId::logitech(0xC53A)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_rgb_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G502 X PLUS wireless gaming mouse.
    #[must_use]
    pub fn g502_x_plus() -> DeviceInfo {
        DeviceInfo {
            id: "g502-x-plus".to_string(),
            name: "Logitech G502 X PLUS".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC095),
            receiver_ids: vec![UsbId::logitech(0xC547), UsbId::logitech(0xC53A)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_rgb_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G502 X LIGHTSPEED wireless gaming mouse.
    #[must_use]
    pub fn g502_x_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g502-x-lightspeed".to_string(),
            name: "Logitech G502 X LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC098),
            receiver_ids: vec![UsbId::logitech(0xC547), UsbId::logitech(0xC53A)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G502 X wired gaming mouse.
    #[must_use]
    pub fn g502_x() -> DeviceInfo {
        DeviceInfo {
            id: "g502-x".to_string(),
            name: "Logitech G502 X".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC099),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: mouse_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G502 LIGHTSPEED wireless gaming mouse.
    #[must_use]
    pub fn g502_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g502-lightspeed".to_string(),
            name: "Logitech G502 LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC08D),
            receiver_ids: vec![UsbId::logitech(0xC539), UsbId::logitech(0xC53A)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_rgb_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G502 HERO wired gaming mouse.
    #[must_use]
    pub fn g502_hero() -> DeviceInfo {
        DeviceInfo {
            id: "g502-hero".to_string(),
            name: "Logitech G502 HERO".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC08B),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: mouse_rgb_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G305 LIGHTSPEED wireless gaming mouse.
    #[must_use]
    pub fn g305_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g305-lightspeed".to_string(),
            name: "Logitech G305 LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC53F),
            receiver_ids: vec![UsbId::logitech(0xC53F)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed],
            capabilities: mouse_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G303 Shroud Edition wireless gaming mouse.
    #[must_use]
    pub fn g303_shroud_edition() -> DeviceInfo {
        DeviceInfo {
            id: "g303-shroud-edition".to_string(),
            name: "Logitech G303 Shroud Edition".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC097),
            receiver_ids: vec![UsbId::logitech(0xC547)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G703 HERO LIGHTSPEED wireless gaming mouse.
    #[must_use]
    pub fn g703_hero() -> DeviceInfo {
        DeviceInfo {
            id: "g703-hero".to_string(),
            name: "Logitech G703 HERO LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC090),
            receiver_ids: vec![UsbId::logitech(0xC539), UsbId::logitech(0xC53A)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_rgb_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G903 HERO LIGHTSPEED wireless gaming mouse.
    #[must_use]
    pub fn g903_hero() -> DeviceInfo {
        DeviceInfo {
            id: "g903-hero".to_string(),
            name: "Logitech G903 HERO LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC091),
            receiver_ids: vec![UsbId::logitech(0xC539), UsbId::logitech(0xC53A)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_rgb_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G203 LIGHTSYNC wired gaming mouse.
    #[must_use]
    pub fn g203_lightsync() -> DeviceInfo {
        DeviceInfo {
            id: "g203-lightsync".to_string(),
            name: "Logitech G203 LIGHTSYNC".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC092),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: mouse_rgb_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G403 HERO wired gaming mouse.
    #[must_use]
    pub fn g403_hero() -> DeviceInfo {
        DeviceInfo {
            id: "g403-hero".to_string(),
            name: "Logitech G403 HERO".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC08F),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: mouse_rgb_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G915 X LIGHTSPEED TKL wireless mechanical keyboard.
    #[must_use]
    pub fn g915_x_lightspeed_tkl() -> DeviceInfo {
        DeviceInfo {
            id: "g915-x-lightspeed-tkl".to_string(),
            name: "Logitech G915 X LIGHTSPEED TKL".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC357),
            receiver_ids: vec![UsbId::logitech(0xC547), UsbId::logitech(0xC54B)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: keyboard_tri_mode(),
            capabilities: keyboard_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G915 X LIGHTSPEED full-size wireless mechanical keyboard.
    #[must_use]
    pub fn g915_x_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g915-x-lightspeed".to_string(),
            name: "Logitech G915 X LIGHTSPEED".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC356),
            receiver_ids: vec![UsbId::logitech(0xC547), UsbId::logitech(0xC54B)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: keyboard_tri_mode(),
            capabilities: keyboard_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G915 TKL LIGHTSPEED wireless mechanical keyboard.
    #[must_use]
    pub fn g915_tkl() -> DeviceInfo {
        DeviceInfo {
            id: "g915-tkl".to_string(),
            name: "Logitech G915 TKL LIGHTSPEED".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC343),
            receiver_ids: vec![UsbId::logitech(0xC545), UsbId::logitech(0xC547)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: keyboard_tri_mode(),
            capabilities: keyboard_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G915 LIGHTSPEED full-size wireless mechanical keyboard.
    #[must_use]
    pub fn g915_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g915-lightspeed".to_string(),
            name: "Logitech G915 LIGHTSPEED".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC33E),
            receiver_ids: vec![UsbId::logitech(0xC541), UsbId::logitech(0xC547)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: keyboard_tri_mode(),
            capabilities: keyboard_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G515 LIGHTSPEED TKL wireless gaming keyboard.
    #[must_use]
    pub fn g515_lightspeed_tkl() -> DeviceInfo {
        DeviceInfo {
            id: "g515-lightspeed-tkl".to_string(),
            name: "Logitech G515 LIGHTSPEED TKL".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC355),
            receiver_ids: vec![UsbId::logitech(0xC547)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: keyboard_tri_mode(),
            capabilities: keyboard_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G815 RGB Mechanical wired gaming keyboard.
    #[must_use]
    pub fn g815_rgb() -> DeviceInfo {
        DeviceInfo {
            id: "g815-rgb".to_string(),
            name: "Logitech G815 RGB Mechanical".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC33F),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: keyboard_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G PRO wired mechanical gaming keyboard.
    #[must_use]
    pub fn g_pro_keyboard() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-keyboard".to_string(),
            name: "Logitech G PRO Keyboard".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC339),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: keyboard_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G PRO X gaming headset (native USB HID status, sidetone, EQ, and auto-off where supported).
    ///
    /// Blue VO!CE and software APO microphone effects remain V2 scope.
    #[must_use]
    pub fn g_pro_x_headset() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-x-headset".to_string(),
            name: "Logitech G PRO X".to_string(),
            kind: DeviceKind::Headset,
            usb_id: UsbId::logitech(0x0AAA),
            receiver_ids: vec![UsbId::logitech(0x0ABA)],
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: vec![
                DeviceCapability::BatteryStatus,
                DeviceCapability::HeadsetSidetone,
                DeviceCapability::HeadsetEqualizer,
                DeviceCapability::HeadsetAutoPowerOff,
            ],
            read_only_reason: None,
        }
    }

    /// Logitech G733 LIGHTSPEED wireless gaming headset.
    #[must_use]
    pub fn g733_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g733-lightspeed".to_string(),
            name: "Logitech G733 LIGHTSPEED".to_string(),
            kind: DeviceKind::Headset,
            usb_id: UsbId::logitech(0x0AB5),
            receiver_ids: vec![
                UsbId::logitech(0x0AB5),
                UsbId::logitech(0x0AFE),
                UsbId::logitech(0x0B1F),
            ],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed],
            capabilities: vec![
                DeviceCapability::BatteryStatus,
                DeviceCapability::HeadsetSidetone,
                DeviceCapability::HeadsetEqualizer,
                DeviceCapability::HeadsetAutoPowerOff,
                DeviceCapability::RgbLighting,
            ],
            read_only_reason: None,
        }
    }

    /// Logitech G535 LIGHTSPEED wireless gaming headset.
    #[must_use]
    pub fn g535_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g535-lightspeed".to_string(),
            name: "Logitech G535 LIGHTSPEED".to_string(),
            kind: DeviceKind::Headset,
            usb_id: UsbId::logitech(0x0AC4),
            receiver_ids: vec![UsbId::logitech(0x0AC4)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed],
            capabilities: vec![
                DeviceCapability::BatteryStatus,
                DeviceCapability::HeadsetSidetone,
                DeviceCapability::HeadsetEqualizer,
                DeviceCapability::HeadsetAutoPowerOff,
            ],
            read_only_reason: None,
        }
    }

    /// Logitech G935 Wireless gaming headset.
    #[must_use]
    pub fn g935_wireless() -> DeviceInfo {
        DeviceInfo {
            id: "g935-wireless".to_string(),
            name: "Logitech G935 Wireless".to_string(),
            kind: DeviceKind::Headset,
            usb_id: UsbId::logitech(0x0A87),
            receiver_ids: vec![UsbId::logitech(0x0A87)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed],
            capabilities: vec![
                DeviceCapability::BatteryStatus,
                DeviceCapability::HeadsetSidetone,
                DeviceCapability::HeadsetEqualizer,
                DeviceCapability::HeadsetAutoPowerOff,
                DeviceCapability::RgbLighting,
            ],
            read_only_reason: None,
        }
    }

    /// Logitech G PRO X 2 LIGHTSPEED wireless gaming headset (read-only pending Centurion support).
    #[must_use]
    pub fn g_pro_x_2_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-x-2-lightspeed".to_string(),
            name: "Logitech G PRO X 2 LIGHTSPEED".to_string(),
            kind: DeviceKind::Headset,
            usb_id: UsbId::logitech(0x0AF7),
            receiver_ids: vec![UsbId::logitech(0x0AF7)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed],
            capabilities: vec![DeviceCapability::BatteryStatus],
            read_only_reason: Some(CENTURION_READ_ONLY_REASON.to_string()),
        }
    }

    /// Logitech G PRO X SUPERLIGHT 2 DEX ergonomic wireless gaming mouse.
    #[must_use]
    pub fn g_pro_x_superlight_2_dex() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-x-superlight-2-dex".to_string(),
            name: "Logitech G PRO X SUPERLIGHT 2 DEX".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC0A4),
            receiver_ids: vec![UsbId::logitech(0xC54D), UsbId::logitech(0xC547)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_extended_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G PRO 2 LIGHTSPEED ambidextrous wireless gaming mouse.
    #[must_use]
    pub fn g_pro_2_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-2-lightspeed".to_string(),
            name: "Logitech G PRO 2 LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC0A2),
            receiver_ids: vec![UsbId::logitech(0xC547), UsbId::logitech(0xC54D)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::WiredUsb, ConnectionMode::Lightspeed],
            capabilities: mouse_extended_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G309 LIGHTSPEED dual-wireless gaming mouse.
    #[must_use]
    pub fn g309_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g309-lightspeed".to_string(),
            name: "Logitech G309 LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC0A1),
            receiver_ids: vec![UsbId::logitech(0xC547)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed, ConnectionMode::Bluetooth],
            capabilities: mouse_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G604 LIGHTSPEED wireless gaming mouse.
    #[must_use]
    pub fn g604_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g604-lightspeed".to_string(),
            name: "Logitech G604 LIGHTSPEED".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC09E),
            receiver_ids: vec![UsbId::logitech(0xC539), UsbId::logitech(0xC53A)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed, ConnectionMode::Bluetooth],
            capabilities: mouse_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G PRO HERO wired gaming mouse.
    #[must_use]
    pub fn g_pro_hero() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-hero".to_string(),
            name: "Logitech G PRO HERO".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC08C),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: mouse_rgb_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G502 Proteus Spectrum wired gaming mouse.
    #[must_use]
    pub fn g502_proteus_spectrum() -> DeviceInfo {
        DeviceInfo {
            id: "g502-proteus-spectrum".to_string(),
            name: "Logitech G502 Proteus Spectrum".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC332),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: mouse_rgb_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G402 Hyperion Fury wired gaming mouse.
    #[must_use]
    pub fn g402_hyperion_fury() -> DeviceInfo {
        DeviceInfo {
            id: "g402-hyperion-fury".to_string(),
            name: "Logitech G402 Hyperion Fury".to_string(),
            kind: DeviceKind::Mouse,
            usb_id: UsbId::logitech(0xC07E),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: mouse_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G PRO X TKL LIGHTSPEED wireless gaming keyboard.
    #[must_use]
    pub fn g_pro_x_tkl() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-x-tkl".to_string(),
            name: "Logitech G PRO X TKL LIGHTSPEED".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC352),
            receiver_ids: vec![UsbId::logitech(0xC547)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: keyboard_tri_mode(),
            capabilities: keyboard_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G PRO X 60 LIGHTSPEED compact wireless gaming keyboard.
    #[must_use]
    pub fn g_pro_x_60() -> DeviceInfo {
        DeviceInfo {
            id: "g-pro-x-60".to_string(),
            name: "Logitech G PRO X 60 LIGHTSPEED".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC353),
            receiver_ids: vec![UsbId::logitech(0xC547)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: keyboard_tri_mode(),
            capabilities: keyboard_wireless_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G915 X wired low-profile mechanical keyboard.
    #[must_use]
    pub fn g915_x_wired() -> DeviceInfo {
        DeviceInfo {
            id: "g915-x-wired".to_string(),
            name: "Logitech G915 X Wired".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC358),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: keyboard_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G513 Carbon wired RGB mechanical keyboard.
    #[must_use]
    pub fn g513_carbon() -> DeviceInfo {
        DeviceInfo {
            id: "g513-carbon".to_string(),
            name: "Logitech G513 Carbon".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC33C),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: keyboard_wired_caps(),
            read_only_reason: None,
        }
    }

    /// Logitech G413 Carbon wired backlit mechanical keyboard.
    #[must_use]
    pub fn g413_carbon() -> DeviceInfo {
        DeviceInfo {
            id: "g413-carbon".to_string(),
            name: "Logitech G413 Carbon".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC33A),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: vec![DeviceCapability::ProgrammableControls],
            read_only_reason: None,
        }
    }

    /// Logitech G213 Prodigy wired RGB gaming keyboard.
    #[must_use]
    pub fn g213_prodigy() -> DeviceInfo {
        DeviceInfo {
            id: "g213-prodigy".to_string(),
            name: "Logitech G213 Prodigy".to_string(),
            kind: DeviceKind::Keyboard,
            usb_id: UsbId::logitech(0xC336),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: vec![
                DeviceCapability::RgbLighting,
                DeviceCapability::GameMode,
            ],
            read_only_reason: None,
        }
    }

    /// Logitech G735 LIGHTSPEED wireless RGB gaming headset.
    #[must_use]
    pub fn g735_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g735-lightspeed".to_string(),
            name: "Logitech G735 LIGHTSPEED".to_string(),
            kind: DeviceKind::Headset,
            usb_id: UsbId::logitech(0x0AD5),
            receiver_ids: vec![UsbId::logitech(0x0AD5)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed, ConnectionMode::Bluetooth],
            capabilities: vec![
                DeviceCapability::BatteryStatus,
                DeviceCapability::HeadsetSidetone,
                DeviceCapability::HeadsetEqualizer,
                DeviceCapability::HeadsetAutoPowerOff,
                DeviceCapability::RgbLighting,
            ],
            read_only_reason: None,
        }
    }

    /// Logitech G435 LIGHTSPEED wireless gaming headset.
    #[must_use]
    pub fn g435_lightspeed() -> DeviceInfo {
        DeviceInfo {
            id: "g435-lightspeed".to_string(),
            name: "Logitech G435 LIGHTSPEED".to_string(),
            kind: DeviceKind::Headset,
            usb_id: UsbId::logitech(0x0ACD),
            receiver_ids: vec![UsbId::logitech(0x0ACD)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed, ConnectionMode::Bluetooth],
            capabilities: vec![DeviceCapability::BatteryStatus],
            read_only_reason: None,
        }
    }

    /// Logitech G432 wired surround gaming headset.
    #[must_use]
    pub fn g432_wired() -> DeviceInfo {
        DeviceInfo {
            id: "g432-wired".to_string(),
            name: "Logitech G432".to_string(),
            kind: DeviceKind::Headset,
            usb_id: UsbId::logitech(0x0A9C),
            receiver_ids: Vec::new(),
            connection_mode: ConnectionMode::WiredUsb,
            supported_connections: vec![ConnectionMode::WiredUsb],
            capabilities: vec![
                DeviceCapability::HeadsetSidetone,
                DeviceCapability::HeadsetEqualizer,
            ],
            read_only_reason: None,
        }
    }

    /// Logitech G ASTRO A50 X wireless gaming headset (read-only pending protocol support).
    #[must_use]
    pub fn astro_a50_x() -> DeviceInfo {
        DeviceInfo {
            id: "astro-a50-x".to_string(),
            name: "Logitech G ASTRO A50 X".to_string(),
            kind: DeviceKind::Headset,
            usb_id: UsbId::logitech(0x0B08),
            receiver_ids: vec![UsbId::logitech(0x0B08)],
            connection_mode: ConnectionMode::Lightspeed,
            supported_connections: vec![ConnectionMode::Lightspeed, ConnectionMode::Bluetooth],
            capabilities: vec![DeviceCapability::BatteryStatus],
            read_only_reason: Some(ASTRO_READ_ONLY_REASON.to_string()),
        }
    }
}

fn mouse_extended_wireless_caps() -> Vec<DeviceCapability> {
    vec![
        DeviceCapability::Dpi,
        DeviceCapability::ExtendedDpi,
        DeviceCapability::PollingRate,
        DeviceCapability::HighSpeedPolling,
        DeviceCapability::OnboardProfiles,
        DeviceCapability::ProgrammableControls,
        DeviceCapability::BatteryStatus,
    ]
}

fn mouse_rgb_wireless_caps() -> Vec<DeviceCapability> {
    vec![
        DeviceCapability::Dpi,
        DeviceCapability::PollingRate,
        DeviceCapability::OnboardProfiles,
        DeviceCapability::ProgrammableControls,
        DeviceCapability::RgbLighting,
        DeviceCapability::BatteryStatus,
    ]
}

fn mouse_wireless_caps() -> Vec<DeviceCapability> {
    vec![
        DeviceCapability::Dpi,
        DeviceCapability::PollingRate,
        DeviceCapability::OnboardProfiles,
        DeviceCapability::ProgrammableControls,
        DeviceCapability::BatteryStatus,
    ]
}

fn mouse_rgb_wired_caps() -> Vec<DeviceCapability> {
    vec![
        DeviceCapability::Dpi,
        DeviceCapability::PollingRate,
        DeviceCapability::OnboardProfiles,
        DeviceCapability::ProgrammableControls,
        DeviceCapability::RgbLighting,
    ]
}

fn mouse_wired_caps() -> Vec<DeviceCapability> {
    vec![
        DeviceCapability::Dpi,
        DeviceCapability::PollingRate,
        DeviceCapability::OnboardProfiles,
        DeviceCapability::ProgrammableControls,
    ]
}

fn keyboard_tri_mode() -> Vec<ConnectionMode> {
    vec![
        ConnectionMode::WiredUsb,
        ConnectionMode::Lightspeed,
        ConnectionMode::Bluetooth,
    ]
}

fn keyboard_wireless_caps() -> Vec<DeviceCapability> {
    vec![
        DeviceCapability::OnboardProfiles,
        DeviceCapability::ProgrammableControls,
        DeviceCapability::RgbLighting,
        DeviceCapability::PerKeyRgb,
        DeviceCapability::BatteryStatus,
    ]
}

fn keyboard_wired_caps() -> Vec<DeviceCapability> {
    vec![
        DeviceCapability::OnboardProfiles,
        DeviceCapability::ProgrammableControls,
        DeviceCapability::RgbLighting,
        DeviceCapability::PerKeyRgb,
    ]
}

fn normalize_name(input: &str) -> String {
    input
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}
