//! Zero-dependency SemVer 2.0.0 parsing, comparison, and update status models.

use std::cmp::Ordering;
use std::fmt;

use crate::DomainError;

/// Pinned GitHub Releases tag URL prefix allowed for update notifications.
pub const PINNED_RELEASES_TAG_PREFIX: &str = "https://github.com/mosmb/LibreGHub/releases/tag/";

/// Single dot-separated identifier inside a SemVer 2.0.0 pre-release label.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PreReleaseId {
    /// Numeric identifier compared by value and ordered before alphanumeric identifiers.
    Numeric(u64),
    /// Alphanumeric or hyphenated identifier compared by ASCII lexical order.
    AlphaNum(String),
}

impl Ord for PreReleaseId {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Numeric(a), Self::Numeric(b)) => a.cmp(b),
            (Self::Numeric(_), Self::AlphaNum(_)) => Ordering::Less,
            (Self::AlphaNum(_), Self::Numeric(_)) => Ordering::Greater,
            (Self::AlphaNum(a), Self::AlphaNum(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreReleaseId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for PreReleaseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Numeric(n) => write!(f, "{n}"),
            Self::AlphaNum(s) => f.write_str(s),
        }
    }
}

/// Precedence-significant SemVer 2.0.0 version (`major.minor.patch[-pre]`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SemVer {
    /// Major version number.
    pub major: u64,
    /// Minor version number.
    pub minor: u64,
    /// Patch version number.
    pub patch: u64,
    /// Optional dot-separated pre-release identifiers (empty for stable releases).
    pub pre_release: Vec<PreReleaseId>,
}

impl SemVer {
    /// Parses a SemVer 2.0.0 string, accepting an optional leading `v`/`V` and ignoring valid `+build` metadata.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        let without_v = trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed);
        if without_v.is_empty() {
            return Err(DomainError::Validation("version string is empty".into()));
        }

        let (without_build, build_meta) = match without_v.split_once('+') {
            Some((left, right)) => (left, Some(right)),
            None => (without_v, None),
        };
        if let Some(meta) = build_meta {
            validate_build_metadata(meta)?;
        }

        let (core, pre_raw) = match without_build.split_once('-') {
            Some((left, right)) => (left, Some(right)),
            None => (without_build, None),
        };

        let mut parts = core.split('.');
        let major = parse_numeric_part(parts.next(), "major")?;
        let minor = parse_numeric_part(parts.next(), "minor")?;
        let patch = parse_numeric_part(parts.next(), "patch")?;
        if parts.next().is_some() {
            return Err(DomainError::Validation(format!(
                "invalid version '{trimmed}': expected major.minor.patch"
            )));
        }

        let pre_release = match pre_raw {
            None => Vec::new(),
            Some(pre) => parse_pre_release(pre, trimmed)?,
        };

        Ok(Self {
            major,
            minor,
            patch,
            pre_release,
        })
    }

    /// Returns `true` when this version has pre-release identifiers.
    #[must_use]
    pub fn is_pre_release(&self) -> bool {
        !self.pre_release.is_empty()
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch)) {
            Ordering::Equal => match (self.pre_release.is_empty(), other.pre_release.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre_release.cmp(&other.pre_release),
            },
            non_eq => non_eq,
        }
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre_release.is_empty() {
            f.write_str("-")?;
            for (idx, id) in self.pre_release.iter().enumerate() {
                if idx > 0 {
                    f.write_str(".")?;
                }
                write!(f, "{id}")?;
            }
        }
        Ok(())
    }
}

/// Result of a manual, opt-in update check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    /// Current version is equal to or newer than the latest published release.
    UpToDate {
        /// Installed LibreGHub version.
        current: SemVer,
    },
    /// A newer release is available from the pinned GitHub repository.
    UpdateAvailable {
        /// Installed LibreGHub version.
        current: SemVer,
        /// Latest published release version.
        latest: SemVer,
        /// Validated release URL starting with [`PINNED_RELEASES_TAG_PREFIX`].
        release_url: String,
    },
    /// The manual update check could not complete or returned invalid data.
    CheckFailed {
        /// Redacted diagnostic failure reason.
        reason: String,
    },
}

/// Validates that a release URL originates strictly from the pinned LibreGHub GitHub tag prefix.
pub fn validate_release_url(url: &str) -> Result<String, DomainError> {
    let trimmed = url.trim();
    let Some(suffix) = trimmed.strip_prefix(PINNED_RELEASES_TAG_PREFIX) else {
        return Err(DomainError::Validation(format!(
            "untrusted release URL origin: expected prefix '{PINNED_RELEASES_TAG_PREFIX}'"
        )));
    };
    if suffix.is_empty()
        || suffix == "."
        || suffix.contains("..")
        || !suffix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
    {
        return Err(DomainError::Validation(
            "release URL tag suffix contains forbidden characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn parse_numeric_part(part: Option<&str>, label: &str) -> Result<u64, DomainError> {
    let raw =
        part.ok_or_else(|| DomainError::Validation(format!("missing {label} version part")))?;
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DomainError::Validation(format!(
            "invalid {label} version component '{raw}'"
        )));
    }
    if raw.len() > 1 && raw.starts_with('0') {
        return Err(DomainError::Validation(format!(
            "leading zero in {label} version component '{raw}'"
        )));
    }
    raw.parse::<u64>()
        .map_err(|_| DomainError::Validation(format!("{label} version overflows u64: '{raw}'")))
}

fn parse_pre_release(pre: &str, full: &str) -> Result<Vec<PreReleaseId>, DomainError> {
    if pre.is_empty() {
        return Err(DomainError::Validation(format!(
            "empty pre-release label in '{full}'"
        )));
    }
    let mut ids = Vec::new();
    for segment in pre.split('.') {
        if segment.is_empty()
            || !segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(DomainError::Validation(format!(
                "invalid pre-release identifier '{segment}' in '{full}'"
            )));
        }
        if segment.bytes().all(|b| b.is_ascii_digit()) {
            if segment.len() > 1 && segment.starts_with('0') {
                return Err(DomainError::Validation(format!(
                    "leading zero in numeric pre-release identifier '{segment}' in '{full}'"
                )));
            }
            let num = segment.parse::<u64>().map_err(|_| {
                DomainError::Validation(format!(
                    "numeric pre-release identifier overflows u64: '{segment}'"
                ))
            })?;
            ids.push(PreReleaseId::Numeric(num));
        } else {
            ids.push(PreReleaseId::AlphaNum(segment.to_string()));
        }
    }
    Ok(ids)
}

fn validate_build_metadata(meta: &str) -> Result<(), DomainError> {
    if meta.is_empty() {
        return Err(DomainError::Validation("empty build metadata".into()));
    }
    for segment in meta.split('.') {
        if segment.is_empty()
            || !segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(DomainError::Validation(format!(
                "invalid build metadata identifier '{segment}'"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stable_prefixed_and_prerelease_versions() {
        let stable = SemVer::parse("v0.6.0").expect("v-prefixed stable");
        assert_eq!(stable.major, 0);
        assert_eq!(stable.minor, 6);
        assert_eq!(stable.patch, 0);
        assert!(!stable.is_pre_release());
        assert_eq!(stable.to_string(), "0.6.0");

        let rc = SemVer::parse("0.6.0-rc.1").expect("rc");
        assert!(rc.is_pre_release());
        assert_eq!(rc.to_string(), "0.6.0-rc.1");

        let with_build = SemVer::parse("V0.6.0+exp.sha.5114f85").expect("build meta");
        assert_eq!(with_build, stable);
    }

    #[test]
    fn semver_ordering_matches_spec() {
        let ordered = [
            "0.5.0",
            "0.6.0-alpha",
            "0.6.0-alpha.1",
            "0.6.0-alpha.2",
            "0.6.0-alpha.10",
            "0.6.0-alpha.beta",
            "0.6.0-beta",
            "0.6.0-beta.2",
            "0.6.0-beta.11",
            "0.6.0-rc.1",
            "0.6.0",
            "0.6.1",
            "1.0.0",
        ];
        let parsed: Vec<SemVer> = ordered
            .iter()
            .map(|s| SemVer::parse(s).expect("valid semver"))
            .collect();
        for pair in parsed.windows(2) {
            assert!(pair[0] < pair[1], "expected {} < {}", pair[0], pair[1]);
        }
    }

    #[test]
    fn rejects_malformed_versions() {
        for bad in [
            "",
            "v",
            "0.6",
            "0.6.0.1",
            "01.2.3",
            "0.02.3",
            "0.2.03",
            "0.6.0-",
            "0.6.0-01",
            "0.6.0-alpha..1",
            "0.6.0-alpha_1",
            "0.6.0+",
            "0.6.0+bad_meta",
            "vv0.6.0",
        ] {
            assert!(SemVer::parse(bad).is_err(), "expected error for '{bad}'");
        }
    }

    #[test]
    fn validates_pinned_release_url_origin() {
        let ok = "https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0";
        assert_eq!(validate_release_url(ok).unwrap(), ok);

        for bad in [
            "http://github.com/mosmb/LibreGHub/releases/tag/v0.6.0",
            "https://evil.example/mosmb/LibreGHub/releases/tag/v0.6.0",
            "https://github.com/other/LibreGHub/releases/tag/v0.6.0",
            "https://github.com/mosmb/LibreGHub/releases/tag/",
            "https://github.com/mosmb/LibreGHub/releases/tag/.",
            "https://github.com/mosmb/LibreGHub/releases/tag/../main",
            "https://github.com/mosmb/LibreGHub/releases/tag/%2e%2e%2fother",
            "https://github.com/mosmb/LibreGHub/releases/tag/%2f",
            "https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0/extra",
            "https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0?redirect=1",
            "https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0#frag",
            "https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0@evil",
        ] {
            assert!(
                validate_release_url(bad).is_err(),
                "expected reject for '{bad}'"
            );
        }
    }
}
