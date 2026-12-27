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
    /// Returns the factual V2 boundary notice for headset software mic FX and Blue VO!CE.
    #[must_use]
    pub fn headset_audio() -> Self {
        Self {
            badge: "V2".to_string(),
            title: "Blue VO!CE & APO Mic FX · Planned for V2".to_string(),
            body: "Hardware EQ (0x8310), sidetone (0x8300), and auto-power-off (0x1F20 v2) are supported where advertised by the headset. Blue VO!CE and software APO microphone effects require a Windows audio driver and remain planned for V2.".to_string(),
        }
    }
}
