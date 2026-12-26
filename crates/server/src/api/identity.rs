//! Who a request acts for, taken from the OIDC session that the auth layer keeps in a cookie.

use axum::{extract::FromRequestParts, http::request::Parts};
use axum_oidc_auth::login::OptionalSession;
use serde::{Deserialize, Serialize};

use super::{ApiError, AppState};
use crate::store;

/// The claims of the ID token that the server uses. The auth layer keeps them in the session
/// cookie, so only what is needed is listed here.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdClaims {
    /// The subject: the stable id of the user at the provider.
    pub sub: String,
    /// The email address, if the provider sent one.
    #[serde(default)]
    pub email: Option<String>,
    /// Whether the provider has verified the email address.
    #[serde(default)]
    pub email_verified: Option<bool>,
    /// The display name, if the provider sent one.
    #[serde(default)]
    pub name: Option<String>,
}

/// The signed-in account of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// The key the account's data is stored under, see [`user_handle`].
    pub handle: String,
    /// The email address from the ID token, as the provider sent it.
    pub email: Option<String>,
    /// The display name from the ID token, as the provider sent it.
    pub name: Option<String>,
}

/// The account a request acts for, read from a browser session or a command line token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentAccount(pub Account);

/// The account a request acts for. A request is either a browser session (OIDC) or a command line
/// token sent as `Authorization: Bearer <token>`.
impl FromRequestParts<AppState> for CurrentAccount {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        #[cfg(test)]
        if let Some(user) = &state.test_user {
            return Ok(CurrentAccount(Account {
                handle: user.to_string(),
                email: None,
                name: None,
            }));
        }

        if let Some(token) = bearer_token(parts) {
            let owner = store::api_tokens::owner_of(
                &state.conn,
                &hash_token(token),
                time::OffsetDateTime::now_utc().unix_timestamp(),
            )
            .await
            .map_err(ApiError::from)?
            .ok_or(ApiError::Unauthorized)?;
            return Ok(CurrentAccount(Account {
                handle: owner.user_id,
                email: owner.email,
                name: owner.display_name,
            }));
        }

        session_account(parts, state).await.map(CurrentAccount)
    }
}

/// The account of a browser session only. Used where a token must not be enough, such as
/// creating new tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionAccount(pub Account);

impl FromRequestParts<AppState> for SessionAccount {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        #[cfg(test)]
        if let Some(user) = &state.test_user {
            return Ok(SessionAccount(Account {
                handle: user.to_string(),
                email: None,
                name: None,
            }));
        }
        session_account(parts, state).await.map(SessionAccount)
    }
}

/// The account of the OIDC session that the auth layer found for this request.
async fn session_account(parts: &mut Parts, state: &AppState) -> Result<Account, ApiError> {
    // The layer checked the ID token when the user signed in, and the cookie that holds the
    // claims is encrypted and authenticated, so nothing is checked again here.
    let session = OptionalSession::<IdClaims>::from_request_parts(parts, state)
        .await
        .map_err(|_| {
            log::error!("the auth layer is not installed for this route");
            ApiError::Unauthorized
        })?
        .0
        .ok_or(ApiError::Unauthorized)?;
    let claims = session.claims;

    Ok(Account {
        handle: user_handle(&claims.sub, claims.email.as_deref(), claims.email_verified),
        email: claims.email,
        name: claims.name,
    })
}

/// The token of an `Authorization: Bearer` header, if there is one.
fn bearer_token(parts: &Parts) -> Option<&str> {
    parts
        .headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::trim)
}

/// The value stored for a token: its SHA-256 as hex. Tokens are random, so no salt is needed.
pub fn hash_token(token: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The user a request acts for. Stored data is keyed by [`user_handle`].
#[derive(Debug, Clone, PartialEq, Eq)]
/// The user a request acts for: the handle under which the account's data is stored.
pub struct CurrentUser(pub String);

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let CurrentAccount(account) = CurrentAccount::from_request_parts(parts, state).await?;
        Ok(CurrentUser(account.handle))
    }
}

/// The key a user's data is stored under: the verified email address, lowercased.
///
/// Without a verified email the OIDC subject is used, so the account still gets its own data.
pub fn user_handle(sub: &str, email: Option<&str>, email_verified: Option<bool>) -> String {
    let email = email
        .map(|email| email.trim().to_lowercase())
        .filter(|email| !email.is_empty());
    match email {
        Some(email) if email_verified == Some(true) => email,
        _ => sub.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_email_is_the_handle() {
        assert_eq!(
            user_handle("sub-123", Some("Alex@Example.com"), Some(true)),
            "alex@example.com"
        );
    }

    #[test]
    fn surrounding_whitespace_is_ignored() {
        assert_eq!(
            user_handle("sub-123", Some("  alex@example.com \n"), Some(true)),
            "alex@example.com"
        );
    }

    #[test]
    fn unverified_email_falls_back_to_subject() {
        assert_eq!(
            user_handle("sub-123", Some("alex@example.com"), Some(false)),
            "sub-123"
        );
        assert_eq!(
            user_handle("sub-123", Some("alex@example.com"), None),
            "sub-123"
        );
    }

    #[test]
    fn missing_or_blank_email_falls_back_to_subject() {
        assert_eq!(user_handle("sub-123", None, Some(true)), "sub-123");
        assert_eq!(user_handle("sub-123", Some("   "), Some(true)), "sub-123");
    }
}

#[cfg(test)]
mod token_tests {
    use super::*;
    use crate::store::{api_tokens, test_db};
    use axum::{extract::FromRequestParts, http::Request};

    async fn parts_with(authorization: Option<&str>) -> Parts {
        let mut builder = Request::builder().uri("/api/v1/projects");
        if let Some(value) = authorization {
            builder = builder.header("authorization", value);
        }
        builder.body(()).unwrap().into_parts().0
    }

    #[tokio::test]
    async fn a_stored_token_acts_as_its_owner() {
        let state = AppState::new(test_db().await);
        let token = "trx_example-token";
        api_tokens::create(
            &state.conn,
            api_tokens::NewToken {
                user_id: "alex@example.com",
                name: "CLI on laptop",
                email: Some("alex@example.com"),
                display_name: Some("Alex"),
                token_hash: &hash_token(token),
                created_at: "2026-11-11T08:00:00+00:00",
                expires_at: 4_102_444_800,
            },
        )
        .await
        .unwrap();

        let mut parts = parts_with(Some(&format!("Bearer {token}"))).await;
        let CurrentAccount(account) = CurrentAccount::from_request_parts(&mut parts, &state)
            .await
            .unwrap();
        assert_eq!(account.handle, "alex@example.com");
        assert_eq!(account.name.as_deref(), Some("Alex"));
    }

    #[tokio::test]
    async fn an_unknown_or_missing_token_is_unauthorized() {
        let state = AppState::new(test_db().await);
        for header in [Some("Bearer trx_unknown"), None] {
            let mut parts = parts_with(header).await;
            let result = CurrentAccount::from_request_parts(&mut parts, &state).await;
            assert!(matches!(result, Err(ApiError::Unauthorized)), "{header:?}");
        }
    }

    #[tokio::test]
    async fn a_token_cannot_create_tokens() {
        let state = AppState::new(test_db().await);
        let mut parts = parts_with(Some("Bearer trx_anything")).await;
        let result = SessionAccount::from_request_parts(&mut parts, &state).await;
        assert!(matches!(result, Err(ApiError::Unauthorized)));
    }

    #[test]
    fn token_hashes_are_stable_and_hide_the_token() {
        let hash = hash_token("trx_secret");
        assert_eq!(hash, hash_token("trx_secret"));
        assert_eq!(hash.len(), 64);
        assert!(!hash.contains("secret"));
    }
}

/// The server with the real auth layer in front of it, as `main` builds it. No request here
/// carries a session, so the layer never needs to reach the provider.
#[cfg(test)]
mod layer_tests {
    use super::*;
    use crate::store::test_db;
    use axum::{
        Router,
        body::Body,
        http::{Method, Request, StatusCode, header},
        routing::get,
    };
    use axum_oidc_auth::{builder::LoginLayer, login::Session};
    use tower::ServiceExt;

    fn layer() -> LoginLayer<IdClaims> {
        crate::test_login_layer()
    }

    async fn send(app: &Router, method: Method, uri: &str) -> axum::response::Response {
        app.clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn the_api_answers_401_without_a_session() {
        let app = super::super::router(AppState::new(test_db().await)).layer(layer());
        let response = send(&app, Method::GET, "/api/v1/projects").await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn a_page_without_a_session_goes_to_the_sign_in_and_comes_back() {
        async fn page(_session: Session<IdClaims>) -> &'static str {
            "page"
        }
        let app = Router::new()
            .route("/app", get(page).post(page))
            .layer(layer());

        let response = send(&app, Method::GET, "/app").await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            response.headers()[header::LOCATION],
            "/auth?return_to=%2Fapp"
        );

        // A browser cannot repeat a POST after the sign-in.
        let response = send(&app, Method::POST, "/app").await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    /// Another site must not be able to sign a user out with a link or a form.
    #[tokio::test]
    async fn only_a_post_of_this_site_signs_out() {
        let app = Router::new().layer(layer());

        let response = send(&app, Method::GET, "/auth/logout").await;
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers()[header::ALLOW], "POST");

        let request = Request::builder()
            .method(Method::POST)
            .uri("/auth/logout")
            .header("sec-fetch-site", "cross-site")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn a_route_without_the_auth_layer_gives_no_account() {
        let state = AppState::new(test_db().await);
        let mut parts = Request::builder()
            .uri("/api/v1/projects")
            .body(())
            .unwrap()
            .into_parts()
            .0;
        let result = SessionAccount::from_request_parts(&mut parts, &state).await;
        assert!(matches!(result, Err(ApiError::Unauthorized)));
    }

    #[test]
    fn claims_without_optional_fields_are_read() {
        let claims: IdClaims = serde_json::from_str(r#"{"sub":"abc"}"#).unwrap();
        assert_eq!(claims.sub, "abc");
        assert!(claims.email.is_none() && claims.email_verified.is_none() && claims.name.is_none());
    }
}
