//! Full-payload [`SoftwareProfile`] and [`AppProfileRule`] runtime applier for [`DeviceSession`].

use domain::{
    AppProfileRule, CustomPerKeyTheme, DomainError, GameModeConfig, HeadsetEqPreset,
    SoftwareProfile,
};
use hidpp::{DeviceSession, FeatureId, HidTransport};

use crate::host_engine::button_dispatcher::GKEY_VIRTUAL_CID_BASE;

/// Summary of hardware changes applied during a software profile or rule activation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppliedProfileSummary {
    /// Applied software profile identifier, when present.
    pub software_profile_id: Option<String>,
    /// `true` when skipped with zero TX because the session is read-only.
    pub read_only_skipped: bool,
    /// `true` when active DPI stage was written.
    pub dpi_applied: bool,
    /// `true` when `0x2230` angle snapping was written.
    pub angle_snapping_applied: bool,
    /// `true` when `0x2110`/`0x2111` SmartShift was written.
    pub smart_shift_applied: bool,
    /// `true` when polling rate was written.
    pub polling_rate_applied: bool,
    /// Number of RAM-only extended lighting zones applied.
    pub zones_applied: usize,
    /// `true` when a per-key RGB theme frame was written (`0x8081`).
    pub per_key_theme_applied: bool,
    /// `true` when keyboard Game Mode was written.
    pub game_mode_applied: bool,
    /// `true` when Fn-key inversion was written.
    pub fn_inversion_applied: bool,
    /// `true` when headset EQ was written.
    pub headset_eq_applied: bool,
    /// `true` when `0x8010` RAM-only G-key software reporting was enabled.
    pub gkey_software_mode_enabled: bool,
}

impl AppliedProfileSummary {
    /// Returns `true` when at least one writable hardware setting changed.
    #[must_use]
    pub const fn any_applied(&self) -> bool {
        !self.read_only_skipped
            && (self.dpi_applied
                || self.angle_snapping_applied
                || self.smart_shift_applied
                || self.polling_rate_applied
                || self.zones_applied > 0
                || self.per_key_theme_applied
                || self.game_mode_applied
                || self.fn_inversion_applied
                || self.headset_eq_applied
                || self.gkey_software_mode_enabled)
    }
}

/// Applies every supported RAM/live field of a [`SoftwareProfile`] to `session`.
///
/// Read-only sessions return immediately with `read_only_skipped = true` and **0** USB TX.
/// Never touches `0x8100` onboard flash.
pub fn apply_software_profile_to_session<T: HidTransport>(
    session: &mut DeviceSession<T>,
    profile: &SoftwareProfile,
    themes: &[CustomPerKeyTheme],
) -> Result<AppliedProfileSummary, DomainError> {
    profile.validate()?;
    let mut summary = AppliedProfileSummary {
        software_profile_id: Some(profile.id.clone()),
        ..AppliedProfileSummary::default()
    };
    if session.is_read_only() {
        summary.read_only_skipped = true;
        return Ok(summary);
    }

    if let Some(dpi) = &profile.dpi {
        if let Some(stage) = dpi.current() {
            if session.set_dpi(stage).is_ok() {
                summary.dpi_applied = true;
            }
        }
    }
    if let Some(enabled) = profile.angle_snapping {
        if session
            .features()
            .index_of(FeatureId::ANGLE_SNAPPING)
            .is_some()
            && session.set_angle_snapping(enabled).is_ok()
        {
            summary.angle_snapping_applied = true;
        }
    }
    if let Some(smart_shift) = profile.smart_shift {
        let has_ss = session
            .features()
            .index_of(FeatureId::SMART_SHIFT_ENHANCED)
            .is_some()
            || session
                .features()
                .index_of(FeatureId::SMART_SHIFT)
                .is_some();
        if has_ss && session.set_smart_shift(smart_shift).is_ok() {
            summary.smart_shift_applied = true;
        }
    }
    if let Some(rate) = profile.polling_rate {
        if session.set_polling_rate(rate).is_ok() {
            summary.polling_rate_applied = true;
        }
    }
    for zone in &profile.lighting_zones {
        if session.set_zone_lighting(zone).is_ok() {
            summary.zones_applied += 1;
        }
    }
    if let Some(theme_name) = &profile.per_key_theme {
        if apply_named_per_key_theme(session, theme_name, themes) {
            summary.per_key_theme_applied = true;
        }
    }
    if let Some(game_mode) = &profile.game_mode {
        if session.set_game_mode(game_mode).is_ok() {
            summary.game_mode_applied = true;
        }
    }
    if let Some(fn_inv) = &profile.fn_inversion {
        if session
            .set_fn_inversion(fn_inv.inverted, fn_inv.host_index)
            .is_ok()
        {
            summary.fn_inversion_applied = true;
        }
    }
    if let Some(eq) = &profile.headset_eq {
        if session.features().index_of(FeatureId::EQUALIZER).is_some()
            && session.set_equalizer(eq).is_ok()
        {
            summary.headset_eq_applied = true;
        }
    }
    let has_gkey_bindings = profile
        .primary_assignments
        .iter()
        .chain(profile.gshift_assignments.iter())
        .any(|b| b.control_id >= GKEY_VIRTUAL_CID_BASE);
    if has_gkey_bindings
        && session.features().index_of(FeatureId::GKEY).is_some()
        && session.set_gkey_software_mode(true).is_ok()
    {
        summary.gkey_software_mode_enabled = true;
    }

    Ok(summary)
}

/// Applies all Wave 1/2 extended targets carried by an [`AppProfileRule`].
///
/// Read-only sessions return immediately with `read_only_skipped = true` and **0** USB TX.
pub fn apply_auto_switch_rule_to_session<T: HidTransport>(
    session: &mut DeviceSession<T>,
    rule: &AppProfileRule,
    profiles: &[SoftwareProfile],
    themes: &[CustomPerKeyTheme],
) -> Result<AppliedProfileSummary, DomainError> {
    rule.validate()?;
    let mut summary = AppliedProfileSummary::default();
    if session.is_read_only() {
        summary.read_only_skipped = true;
        return Ok(summary);
    }

    if let Some(profile_id) = &rule.target_software_profile_id {
        if let Some(profile) = profiles.iter().find(|p| p.id == *profile_id) {
            summary = apply_software_profile_to_session(session, profile, themes)?;
        }
    }
    if let Some(stage) = rule.target_dpi {
        if session.set_dpi(stage).is_ok() {
            summary.dpi_applied = true;
        }
    }
    if let Some(rate) = rule.target_polling_rate {
        if session.set_polling_rate(rate).is_ok() {
            summary.polling_rate_applied = true;
        }
    }
    if let Some(lighting) = rule.target_lighting {
        if session.set_lighting(&lighting).is_ok() {
            summary.zones_applied += 1;
        }
    }
    if let Some(theme_name) = &rule.target_per_key_theme {
        if apply_named_per_key_theme(session, theme_name, themes) {
            summary.per_key_theme_applied = true;
        }
    }
    if let Some(preset) = rule.target_eq_preset {
        if apply_eq_preset(session, preset) {
            summary.headset_eq_applied = true;
        }
    }
    if let Some(game_mode_enabled) = rule.target_game_mode {
        let cfg = if game_mode_enabled {
            GameModeConfig::windows_key_locked()
        } else {
            GameModeConfig::off()
        };
        if session.set_game_mode(&cfg).is_ok() {
            summary.game_mode_applied = true;
        }
    }
    Ok(summary)
}

fn apply_named_per_key_theme<T: HidTransport>(
    session: &mut DeviceSession<T>,
    theme_name: &str,
    themes: &[CustomPerKeyTheme],
) -> bool {
    if !session.supports_per_key_lighting() {
        return false;
    }
    let Some(theme) = themes
        .iter()
        .find(|t| t.name().eq_ignore_ascii_case(theme_name))
    else {
        return false;
    };
    let Ok(frame) = theme.to_frame(100) else {
        return false;
    };
    session.set_per_key_lighting(&frame).is_ok()
}

fn apply_eq_preset<T: HidTransport>(
    session: &mut DeviceSession<T>,
    preset: HeadsetEqPreset,
) -> bool {
    if session.features().index_of(FeatureId::EQUALIZER).is_none() {
        return false;
    }
    let Ok(mut target) = session.read_equalizer() else {
        return false;
    };
    target.apply_preset(preset);
    session.set_equalizer(&target).is_ok()
}
