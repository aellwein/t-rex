//! Version information: the build the server runs, shown in the page footer.

use serde::{Deserialize, Serialize};

/// The build the server runs, for the footer. Returned by `GET /api/v1/version`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionInfo {
    /// Git description of the build, e.g. the commit hash.
    pub version: String,
    /// The full hash of the git commit the build was made from, in lowercase hexadecimal. Missing
    /// if the build knows no commit, for example when it was made outside a git checkout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_without_a_commit_is_still_read() {
        let info: VersionInfo = serde_json::from_str(r#"{"version":"v1.0.11"}"#).unwrap();
        assert_eq!(info.commit, None);
    }

    #[test]
    fn a_missing_commit_is_not_written() {
        let info = VersionInfo {
            version: "v1.0.11".to_string(),
            commit: None,
        };
        assert_eq!(
            serde_json::to_string(&info).unwrap(),
            r#"{"version":"v1.0.11"}"#
        );
    }

    #[test]
    fn a_commit_round_trips() {
        let info = VersionInfo {
            version: "v1.0.11".to_string(),
            commit: Some("a1b2c3d4e5f60718293a4b5c6d7e8f9012345678".to_string()),
        };
        let json = serde_json::to_string(&info).unwrap();
        assert_eq!(serde_json::from_str::<VersionInfo>(&json).unwrap(), info);
    }
}
