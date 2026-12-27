//! Strict opt-in manual update checker with injectable transport and pinned GitHub origin validation.

use std::process::Command;

use data::{parse_json, JsonValue};
use domain::{
    redact_report_text, validate_release_url, SemVer, UpdateStatus, PINNED_RELEASES_TAG_PREFIX,
};

/// Pinned GitHub Releases API endpoint for LibreGHub.
pub const GITHUB_LATEST_RELEASE_API_URL: &str =
    "https://api.github.com/repos/mosmb/LibreGHub/releases/latest";
/// Maximum accepted HTTP response body size in bytes (`256 KiB`).
pub const MAX_UPDATE_RESPONSE_BYTES: usize = 262_144;
/// Maximum curl execution time in seconds.
pub const UPDATE_CHECK_TIMEOUT_SECS: u32 = 5;

/// Injectable manual update checker port (never called automatically or in the background).
pub trait UpdateChecker {
    /// Checks the latest release against `current`.
    fn check_latest(&self, current: &SemVer) -> UpdateStatus;
}

/// Parses a GitHub `releases/latest` JSON payload and validates SemVer and `html_url` origin.
#[must_use]
pub fn parse_github_release_response(current: &SemVer, body: &str) -> UpdateStatus {
    if body.len() > MAX_UPDATE_RESPONSE_BYTES {
        return UpdateStatus::CheckFailed {
            reason: format!("update response exceeds {MAX_UPDATE_RESPONSE_BYTES} bytes"),
        };
    }

    let parsed = match parse_json(body) {
        Ok(value) => value,
        Err(err) => {
            return UpdateStatus::CheckFailed {
                reason: redact_report_text(&format!("invalid release JSON: {err}"), &[]),
            };
        }
    };

    let Some(tag_name) = parsed.get("tag_name").and_then(JsonValue::as_str) else {
        return UpdateStatus::CheckFailed {
            reason: "release JSON missing string 'tag_name'".into(),
        };
    };
    let Some(html_url) = parsed.get("html_url").and_then(JsonValue::as_str) else {
        return UpdateStatus::CheckFailed {
            reason: "release JSON missing string 'html_url'".into(),
        };
    };

    let latest = match SemVer::parse(tag_name) {
        Ok(version) => version,
        Err(err) => {
            return UpdateStatus::CheckFailed {
                reason: redact_report_text(
                    &format!("invalid release tag '{tag_name}': {err}"),
                    &[],
                ),
            };
        }
    };

    let validated_url = match validate_release_url(html_url) {
        Ok(url) => url,
        Err(err) => {
            return UpdateStatus::CheckFailed {
                reason: redact_report_text(&err.to_string(), &[]),
            };
        }
    };

    if latest > *current {
        UpdateStatus::UpdateAvailable {
            current: current.clone(),
            latest,
            release_url: validated_url,
        }
    } else {
        UpdateStatus::UpToDate {
            current: current.clone(),
        }
    }
}

/// Offline mock update checker used by `--mock`, unit tests, and `--self-test`.
#[derive(Debug, Clone)]
pub struct MockUpdateChecker {
    outcome: MockOutcome,
}

#[derive(Debug, Clone)]
enum MockOutcome {
    ResponseJson(String),
    Failure(String),
}

impl MockUpdateChecker {
    /// Returns an offline checker that reports `current` as up to date via the JSON parser.
    #[must_use]
    pub fn up_to_date(current: &SemVer) -> Self {
        let json = format!(
            r#"{{"tag_name":"v{current}","html_url":"{PINNED_RELEASES_TAG_PREFIX}v{current}"}}"#
        );
        Self::with_response(json)
    }

    /// Returns an offline checker backed by an explicit raw GitHub release JSON body.
    #[must_use]
    pub fn with_response(body: String) -> Self {
        Self {
            outcome: MockOutcome::ResponseJson(body),
        }
    }

    /// Returns an offline checker reporting an available release at `tag_name` and `html_url`.
    #[must_use]
    pub fn update_available(tag_name: &str, html_url: &str) -> Self {
        let json = format!(r#"{{"tag_name":"{tag_name}","html_url":"{html_url}"}}"#);
        Self::with_response(json)
    }

    /// Returns an offline checker that fails with `reason`.
    #[must_use]
    pub fn failing(reason: &str) -> Self {
        Self {
            outcome: MockOutcome::Failure(reason.to_string()),
        }
    }
}

impl UpdateChecker for MockUpdateChecker {
    fn check_latest(&self, current: &SemVer) -> UpdateStatus {
        match &self.outcome {
            MockOutcome::ResponseJson(body) => parse_github_release_response(current, body),
            MockOutcome::Failure(reason) => UpdateStatus::CheckFailed {
                reason: redact_report_text(reason, &[]),
            },
        }
    }
}

/// Live opt-in update checker invoking `curl` directly (zero shell interpolation).
#[derive(Debug, Default, Clone, Copy)]
pub struct CurlUpdateChecker;

impl UpdateChecker for CurlUpdateChecker {
    fn check_latest(&self, current: &SemVer) -> UpdateStatus {
        let max_time = UPDATE_CHECK_TIMEOUT_SECS.to_string();
        let max_size = MAX_UPDATE_RESPONSE_BYTES.to_string();
        let output = match Command::new("curl")
            .args([
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--max-time",
                &max_time,
                "--max-filesize",
                &max_size,
                "-H",
                "Accept: application/vnd.github+json",
                "-H",
                "User-Agent: LibreGHub",
                GITHUB_LATEST_RELEASE_API_URL,
            ])
            .output()
        {
            Ok(out) => out,
            Err(err) => {
                return UpdateStatus::CheckFailed {
                    reason: redact_report_text(&format!("failed to execute curl: {err}"), &[]),
                };
            }
        };

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = stderr.trim();
            let reason = if detail.is_empty() {
                format!("curl exited with status {}", output.status)
            } else {
                detail.to_string()
            };
            return UpdateStatus::CheckFailed {
                reason: redact_report_text(&reason, &[]),
            };
        }

        if output.stdout.len() > MAX_UPDATE_RESPONSE_BYTES {
            return UpdateStatus::CheckFailed {
                reason: format!("update response exceeds {MAX_UPDATE_RESPONSE_BYTES} bytes"),
            };
        }

        let body = match std::str::from_utf8(&output.stdout) {
            Ok(text) => text,
            Err(err) => {
                return UpdateStatus::CheckFailed {
                    reason: redact_report_text(&format!("invalid UTF-8 response: {err}"), &[]),
                };
            }
        };

        parse_github_release_response(current, body)
    }
}

/// Parses `env!("CARGO_PKG_VERSION")` into a [`SemVer`].
#[must_use]
pub fn current_package_version() -> SemVer {
    SemVer::parse(env!("CARGO_PKG_VERSION"))
        .unwrap_or_else(|err| panic!("invalid CARGO_PKG_VERSION: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_update_available_and_up_to_date_and_rejects_spoofed_origin() {
        let current = SemVer::parse("0.5.0").expect("current");
        let newer = MockUpdateChecker::update_available(
            "v0.6.0",
            "https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0",
        );
        assert_eq!(
            newer.check_latest(&current),
            UpdateStatus::UpdateAvailable {
                current: current.clone(),
                latest: SemVer::parse("0.6.0").expect("latest"),
                release_url: "https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0".into(),
            }
        );

        let same = MockUpdateChecker::up_to_date(&current);
        assert_eq!(
            same.check_latest(&current),
            UpdateStatus::UpToDate {
                current: current.clone()
            }
        );

        let prerelease = MockUpdateChecker::update_available(
            "v0.6.0-rc.1",
            "https://github.com/mosmb/LibreGHub/releases/tag/v0.6.0-rc.1",
        );
        assert!(matches!(
            prerelease.check_latest(&SemVer::parse("0.6.0").expect("stable")),
            UpdateStatus::UpToDate { .. }
        ));

        let spoofed = MockUpdateChecker::update_available(
            "v9.9.9",
            "https://evil.example/mosmb/LibreGHub/releases/tag/v9.9.9",
        );
        assert!(matches!(
            spoofed.check_latest(&current),
            UpdateStatus::CheckFailed { .. }
        ));

        let oversized = "x".repeat(MAX_UPDATE_RESPONSE_BYTES + 1);
        assert!(matches!(
            parse_github_release_response(&current, &oversized),
            UpdateStatus::CheckFailed { .. }
        ));
    }
}
