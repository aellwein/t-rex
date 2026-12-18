//! HTTP client for the t-rex REST API. Every request carries the saved token, if there is one.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use dto::{ErrorBody, MAX_LIMIT, Page};
use reqwest::{
    Method, StatusCode,
    blocking::{Client as Http, RequestBuilder, Response},
};
use serde::{Serialize, de::DeserializeOwned};

/// HTTP client for the REST API. It holds the server address and the token, and turns the answers into values or readable errors.
pub struct Client {
    base: String,
    token: Option<String>,
    http: Http,
}

impl Client {
    /// A client for `server` with a 30 second timeout. The token, if any, is sent with every request.
    pub fn new(server: &str, token: Option<String>) -> Result<Self> {
        Self::with_timeout(server, token, Duration::from_secs(30))
    }

    /// A client with a short timeout, for shell completion: a slow server must not stall the shell.
    pub fn quick(server: &str, token: Option<String>) -> Result<Self> {
        Self::with_timeout(server, token, Duration::from_secs(2))
    }

    /// Builds a client with the given timeout. Fails if the server address is empty, and says how to set one.
    fn with_timeout(server: &str, token: Option<String>, timeout: Duration) -> Result<Self> {
        let base = server.trim().trim_end_matches('/').to_string();
        if base.is_empty() {
            bail!("no server address: run `t-rex login --server <URL>` or set T_REX_SERVER");
        }
        let http = Http::builder()
            .timeout(timeout)
            .user_agent(concat!("t-rex-cli/", env!("CARGO_PKG_VERSION")))
            .build()
            .context("creating the HTTP client")?;
        Ok(Self { base, token, http })
    }

    /// Starts a request to `path` on the server, with the bearer token when there is one.
    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        let mut request = self.http.request(method, format!("{}{}", self.base, path));
        if let Some(token) = &self.token {
            request = request.bearer_auth(token);
        }
        request
    }

    /// Sends a GET request and decodes the JSON answer.
    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        read_json(
            self.request(Method::GET, path)
                .send()
                .context("could not reach the server")?,
        )
    }

    /// Reads every item of a list, one page at a time. `path` may already carry a query string.
    pub fn get_all<T: DeserializeOwned>(&self, path: &str) -> Result<Vec<T>> {
        let separator = if path.contains('?') { '&' } else { '?' };
        let mut items = Vec::new();
        loop {
            let page: Page<T> = self.get(&format!(
                "{path}{separator}limit={MAX_LIMIT}&offset={}",
                items.len()
            ))?;
            let more = page.has_more() && !page.items.is_empty();
            items.extend(page.items);
            if !more {
                return Ok(items);
            }
        }
    }

    /// Sends `body` as JSON with the given method, and decodes the JSON answer.
    pub fn send<B: Serialize, T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let response = self
            .request(method, path)
            .json(body)
            .send()
            .context("could not reach the server")?;
        read_json(response)
    }

    /// Sends a DELETE request. Fails unless the server answers with a success status.
    pub fn delete(&self, path: &str) -> Result<()> {
        let response = self
            .request(Method::DELETE, path)
            .send()
            .context("could not reach the server")?;
        check(response).map(|_| ())
    }
}

/// Unauthenticated POST, used by the login exchange.
pub fn post_anonymous<B: Serialize, T: DeserializeOwned>(
    server: &str,
    path: &str,
    body: &B,
) -> Result<T> {
    let http = Http::builder().timeout(Duration::from_secs(30)).build()?;
    let base = server.trim().trim_end_matches('/');
    let response = http
        .post(format!("{base}{path}"))
        .json(body)
        .send()
        .context("could not reach the server")?;
    read_json(response)
}

/// Reads a successful answer as JSON, or turns the error answer into an error.
fn read_json<T: DeserializeOwned>(response: Response) -> Result<T> {
    let response = check(response)?;
    response
        .json()
        .context("the server sent an unexpected answer")
}

/// Turns error answers into messages a person can act on.
fn check(response: Response) -> Result<Response> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    if status == StatusCode::UNAUTHORIZED {
        bail!("not signed in: run `t-rex login`");
    }
    match response.json::<ErrorBody>() {
        Ok(body) => bail!("{}", body.error),
        Err(_) => bail!("the server answered {status}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_server::{MockServer, Reply};
    use dto::{Me, Project, ProjectInput};
    use serde_json::json;

    fn project(id: i64, name: &str) -> Project {
        Project {
            id,
            name: name.to_string(),
            color: "#3b82f6".to_string(),
            archived: false,
        }
    }

    #[test]
    fn an_empty_address_is_rejected_with_a_hint() {
        let err = Client::new(" / ", None).err().expect("an error");
        assert!(err.to_string().contains("T_REX_SERVER"), "{err}");
    }

    #[test]
    fn get_decodes_the_answer_and_sends_the_token() {
        let server = MockServer::start(vec![Reply::ok(
            json!({"email": "jane@example.com", "name": "Jane Doe"}).to_string(),
        )]);
        let client = Client::new(&server.base, Some("trx_test".to_string())).unwrap();

        let me: Me = client.get("/api/v1/me").unwrap();

        assert_eq!(me.name.as_deref(), Some("Jane Doe"));
        let received = server.finish();
        assert_eq!(received[0].method, "GET");
        assert_eq!(received[0].path, "/api/v1/me");
        assert_eq!(
            received[0].authorization.as_deref(),
            Some("Bearer trx_test")
        );
    }

    #[test]
    fn requests_without_a_token_send_no_authorization_header() {
        let server = MockServer::start(vec![Reply::ok(r#"{"version":"1.0.0"}"#)]);
        let client = Client::new(&server.base, None).unwrap();

        let _: dto::VersionInfo = client.get("/api/v1/version").unwrap();

        assert_eq!(server.finish()[0].authorization, None);
    }

    #[test]
    fn a_trailing_slash_in_the_address_is_ignored() {
        let server = MockServer::start(vec![Reply::ok(r#"{"version":"1.0.0"}"#)]);
        let client = Client::new(&format!("{}/", server.base), None).unwrap();

        let _: dto::VersionInfo = client.get("/api/v1/version").unwrap();

        assert_eq!(server.finish()[0].path, "/api/v1/version");
    }

    #[test]
    fn get_all_reads_every_page() {
        let first = json!({
            "items": [project(1, "Website"), project(2, "Shop")],
            "total": 3,
            "limit": MAX_LIMIT,
            "offset": 0,
        });
        let second = json!({
            "items": [project(3, "Docs")],
            "total": 3,
            "limit": MAX_LIMIT,
            "offset": 2,
        });
        let server = MockServer::start(vec![
            Reply::ok(first.to_string()),
            Reply::ok(second.to_string()),
        ]);
        let client = Client::new(&server.base, None).unwrap();

        let projects: Vec<Project> = client.get_all("/api/v1/projects").unwrap();

        let names: Vec<_> = projects.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Website", "Shop", "Docs"]);
        let received = server.finish();
        assert_eq!(
            received[0].path,
            format!("/api/v1/projects?limit={MAX_LIMIT}&offset=0")
        );
        assert_eq!(
            received[1].path,
            format!("/api/v1/projects?limit={MAX_LIMIT}&offset=2")
        );
    }

    #[test]
    fn get_all_keeps_an_existing_query_string() {
        let page = json!({"items": [], "total": 0, "limit": MAX_LIMIT, "offset": 0});
        let server = MockServer::start(vec![Reply::ok(page.to_string())]);
        let client = Client::new(&server.base, None).unwrap();

        let _: Vec<Project> = client
            .get_all("/api/v1/time-entries?from=2026-12-01")
            .unwrap();

        assert_eq!(
            server.finish()[0].path,
            format!("/api/v1/time-entries?from=2026-12-01&limit={MAX_LIMIT}&offset=0")
        );
    }

    #[test]
    fn send_posts_the_body_as_json() {
        let input = ProjectInput {
            name: "Website".to_string(),
            color: "#3b82f6".to_string(),
            archived: false,
        };
        let server = MockServer::start(vec![Reply::with_status(
            201,
            json!(project(7, "Website")).to_string(),
        )]);
        let client = Client::new(&server.base, Some("trx_test".to_string())).unwrap();

        let created: Project = client
            .send(Method::POST, "/api/v1/projects", &input)
            .unwrap();

        assert_eq!(created.id, 7);
        let received = server.finish();
        assert_eq!(received[0].method, "POST");
        let sent: serde_json::Value = serde_json::from_str(&received[0].body).unwrap();
        assert_eq!(sent["name"], "Website");
        assert_eq!(sent["color"], "#3b82f6");
    }

    #[test]
    fn delete_succeeds_on_a_success_status() {
        let server = MockServer::start(vec![Reply::with_status(204, "")]);
        let client = Client::new(&server.base, None).unwrap();

        client.delete("/api/v1/projects/7").unwrap();

        assert_eq!(server.finish()[0].method, "DELETE");
    }

    #[test]
    fn an_unauthorized_answer_asks_for_a_sign_in() {
        let server = MockServer::start(vec![Reply::with_status(401, "")]);
        let client = Client::new(&server.base, Some("trx_old".to_string())).unwrap();

        let err = client.get::<Me>("/api/v1/me").expect_err("an error");

        assert_eq!(err.to_string(), "not signed in: run `t-rex login`");
    }

    #[test]
    fn an_error_body_gives_its_message() {
        let server = MockServer::start(vec![Reply::with_status(
            404,
            r#"{"error":"project not found"}"#,
        )]);
        let client = Client::new(&server.base, None).unwrap();

        let err = client
            .get::<Project>("/api/v1/projects/9")
            .expect_err("an error");

        assert_eq!(err.to_string(), "project not found");
    }

    #[test]
    fn an_error_without_a_body_gives_the_status() {
        let server = MockServer::start(vec![Reply::with_status(500, "oops")]);
        let client = Client::new(&server.base, None).unwrap();

        let err = client.get::<Me>("/api/v1/me").expect_err("an error");

        assert!(err.to_string().contains("500"), "{err}");
    }

    #[test]
    fn a_delete_error_gives_its_message() {
        let server = MockServer::start(vec![Reply::with_status(
            400,
            r#"{"error":"project still has time records"}"#,
        )]);
        let client = Client::new(&server.base, None).unwrap();

        let err = client.delete("/api/v1/projects/1").expect_err("an error");

        assert_eq!(err.to_string(), "project still has time records");
    }

    #[test]
    fn an_unexpected_answer_is_reported() {
        let server = MockServer::start(vec![Reply::ok("not json")]);
        let client = Client::new(&server.base, None).unwrap();

        let err = client.get::<Me>("/api/v1/me").expect_err("an error");

        assert_eq!(err.to_string(), "the server sent an unexpected answer");
    }

    #[test]
    fn an_unreachable_server_is_reported() {
        // Nothing listens on port 1, so the connection is refused at once.
        let client = Client::new("http://127.0.0.1:1", None).unwrap();

        let err = client.get::<Me>("/api/v1/me").expect_err("an error");

        assert_eq!(err.to_string(), "could not reach the server");
    }

    #[test]
    fn post_anonymous_sends_no_token() {
        let server = MockServer::start(vec![Reply::ok(r#"{"version":"1.0.0"}"#)]);

        let _: dto::VersionInfo = post_anonymous(
            &format!("{}/", server.base),
            "/api/v1/cli/token",
            &json!({}),
        )
        .unwrap();

        let received = server.finish();
        assert_eq!(received[0].method, "POST");
        assert_eq!(received[0].path, "/api/v1/cli/token");
        assert_eq!(received[0].authorization, None);
    }

    #[test]
    fn the_quick_client_has_the_same_checks() {
        assert!(Client::quick("", None).is_err());
        assert!(Client::quick("http://127.0.0.1:1", None).is_ok());
    }
}
