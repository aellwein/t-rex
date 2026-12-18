//! Shell completion for names that live on the server: projects and absence kinds. The shell asks for
//! candidates on each TAB, so this stays quick and quiet. Any problem gives no candidates.

use std::{env, ffi::OsStr};

use anyhow::Result;
use clap_complete::engine::CompletionCandidate;
use dto::{AbsenceKind, Project};

use crate::client::Client;
use crate::config::{self, Config};

/// Names of the active projects that start with what was typed.
pub fn complete_project(current: &OsStr) -> Vec<CompletionCandidate> {
    let names = fetch(|client| {
        let projects: Vec<Project> = client.get_all("/api/v1/projects")?;
        Ok(projects
            .into_iter()
            .filter(|project| !project.archived)
            .map(|project| project.name)
            .collect())
    });
    matching(names, current)
}

/// Names of the absence kinds that start with what was typed.
pub fn complete_absence(current: &OsStr) -> Vec<CompletionCandidate> {
    let names = fetch(|client| {
        let kinds: Vec<AbsenceKind> = client.get_all("/api/v1/absence-kinds")?;
        Ok(kinds.into_iter().map(|kind| kind.name).collect())
    });
    matching(names, current)
}

/// Runs one request with the saved server and token. Any failure gives no names.
fn fetch(request: impl FnOnce(&Client) -> Result<Vec<String>>) -> Vec<String> {
    let Ok(saved) = config::load() else {
        return Vec::new();
    };
    let env_server = env::var("T_REX_SERVER").ok();
    fetch_with(saved, env_server, request)
}

/// Runs one request with the given server and token. The variable overrides the saved server, as on the command line.
fn fetch_with(
    saved: Config,
    env_server: Option<String>,
    request: impl FnOnce(&Client) -> Result<Vec<String>>,
) -> Vec<String> {
    let server = env_server.or(saved.server);
    let (Some(server), Some(token)) = (server, saved.token) else {
        return Vec::new();
    };
    let Ok(client) = Client::quick(&server, Some(token)) else {
        return Vec::new();
    };
    request(&client).unwrap_or_default()
}

/// Keeps the names that start with what is typed so far, ignoring case.
fn matching(names: Vec<String>, current: &OsStr) -> Vec<CompletionCandidate> {
    let prefix = current.to_string_lossy().to_lowercase();
    names
        .into_iter()
        .filter(|name| name.to_lowercase().starts_with(&prefix))
        .map(CompletionCandidate::new)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::{MockServer, Reply};
    use dto::Project;
    use serde_json::json;
    use std::ffi::OsStr;

    fn saved(server: Option<&str>, token: Option<&str>) -> Config {
        Config {
            server: server.map(str::to_string),
            token: token.map(str::to_string),
            token_id: None,
        }
    }

    fn names(candidates: Vec<CompletionCandidate>) -> Vec<String> {
        candidates
            .iter()
            .map(|c| c.get_value().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn matching_keeps_the_names_that_start_with_the_text_ignoring_case() {
        let names_in = vec![
            "Website".to_string(),
            "Shop".to_string(),
            "webmail".to_string(),
        ];
        let found = names(matching(names_in, OsStr::new("WEB")));
        assert_eq!(found, ["Website", "webmail"]);
    }

    #[test]
    fn an_empty_prefix_keeps_every_name() {
        let names_in = vec!["Website".to_string(), "Shop".to_string()];
        assert_eq!(
            names(matching(names_in, OsStr::new(""))),
            ["Website", "Shop"]
        );
    }

    #[test]
    fn without_a_token_there_are_no_candidates() {
        let found = fetch_with(saved(Some("http://127.0.0.1:1"), None), None, |_| {
            Ok(vec!["Website".to_string()])
        });
        assert!(found.is_empty());
    }

    #[test]
    fn without_a_server_there_are_no_candidates() {
        let found = fetch_with(saved(None, Some("trx_test")), None, |_| {
            Ok(vec!["Website".to_string()])
        });
        assert!(found.is_empty());
    }

    #[test]
    fn a_failed_request_gives_no_candidates() {
        let found = fetch_with(
            saved(Some("http://127.0.0.1:1"), Some("trx_test")),
            None,
            |client| {
                client
                    .get_all::<Project>("/api/v1/projects")
                    .map(|_| Vec::new())
            },
        );
        assert!(found.is_empty());
    }

    #[test]
    fn the_environment_server_overrides_the_saved_one() {
        let server = MockServer::start(vec![Reply::ok(
            json!({"items": [{"id": 1, "name": "Website", "color": "#3b82f6", "archived": false}],
                   "total": 1, "limit": 200, "offset": 0})
            .to_string(),
        )]);
        let found = fetch_with(
            saved(Some("http://127.0.0.1:1"), Some("trx_test")),
            Some(server.base.clone()),
            |client| {
                let projects: Vec<Project> = client.get_all("/api/v1/projects")?;
                Ok(projects.into_iter().map(|p| p.name).collect())
            },
        );
        assert_eq!(found, ["Website"]);
        server.finish();
    }
}
