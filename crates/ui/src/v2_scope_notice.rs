//! Factual notice describing capabilities intentionally deferred beyond V1.

/// Non-interactive boundary notice shown where a deferred capability is documented.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct V2ScopeNotice {
    /// Short badge label (for example `V2`).
    pub badge: String,
    /// Factual heading.
    pub title: String,
    /// Factual explanation of V1 coverage and the V2 deferral reason.
    pub body: String,
}

impl V2ScopeNotice {
    /// Returns the factual V2 boundary notice for headset audio EQ and Blue VO!CE.
    #[must_use]
    pub fn headset_audio() -> Self {
        Self {
            badge: "V2".to_string(),
            title: "Software EQ & Blue VO!CE · Planned for V2".to_string(),
            body: "V1 exposes verified native USB HID++ controls only. Software audio EQ and Blue VO!CE require a Windows APO audio driver and are scheduled for V2.".to_string(),
        }
    }
}
