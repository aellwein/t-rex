//! Serving the web app from the binary: the built assets, the redirect to sign-in and the index page
//! for the app's own routes.
//!
//! Every file is served with an `ETag`, and a request that repeats it gets `304`. Files whose
//! names carry a content hash (`app-dxh1234.css`) never change, so browsers may keep them for a
//! year; the index page is revalidated on every visit. Text, code and icon files are sent
//! compressed with brotli or gzip when the browser accepts it. The bundle is part of the binary,
//! so each file is compressed once, at the best level, and kept in memory.

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use axum::{
    body::Body,
    http::{HeaderMap, StatusCode, Uri, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use axum_oidc_auth::login::Session;
use flate2::{Compression, write::GzEncoder};
use rust_embed::{EmbeddedFile, RustEmbed};

use crate::api::IdClaims;

/// Filename of the client entry page.
const INDEX_HTML: &str = "index.html";

/// What browsers may do with a file whose name holds its content hash. `private`, because the
/// files are served to signed-in users only, and a shared cache must not hand them to others.
const IMMUTABLE: &str = "private, max-age=31536000, immutable";

/// What browsers must do with every other file: ask again before using it.
const REVALIDATE: &str = "no-cache";

#[derive(RustEmbed)]
#[folder = "../../target/webapp-build/dx/webapp/release/web/public/"]
struct Asset;

/// How the body of a response is compressed. A response that is not compressed has no encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Encoding {
    Brotli,
    Gzip,
}

impl Encoding {
    /// The best encoding that `Accept-Encoding` allows, or `None` to send the file as it is.
    fn negotiate(headers: &HeaderMap) -> Option<Self> {
        let accepted = headers
            .get_all(header::ACCEPT_ENCODING)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .filter_map(|item| {
                let mut parts = item.split(';');
                let name = parts.next()?.trim().to_ascii_lowercase();
                let refused = parts.any(|param| {
                    param
                        .trim()
                        .strip_prefix("q=")
                        .and_then(|q| q.trim().parse::<f32>().ok())
                        .is_some_and(|q| q <= 0.0)
                });
                (!refused).then_some(name)
            })
            .collect::<Vec<_>>();
        if accepted.iter().any(|name| name == "br") {
            Some(Self::Brotli)
        } else if accepted.iter().any(|name| name == "gzip") {
            Some(Self::Gzip)
        } else {
            None
        }
    }

    /// The `Content-Encoding` value, which also keeps the `ETag`s of the variants apart.
    fn label(self) -> &'static str {
        match self {
            Self::Brotli => "br",
            Self::Gzip => "gzip",
        }
    }

    /// The compressed bytes; empty if compressing failed.
    fn compress(self, data: &[u8]) -> Vec<u8> {
        match self {
            Self::Brotli => {
                let mut out = Vec::new();
                let params = brotli::enc::BrotliEncoderParams {
                    quality: 11,
                    ..Default::default()
                };
                // Writing to a Vec cannot fail.
                let _ = brotli::BrotliCompress(&mut &*data, &mut out, &params);
                out
            }
            Self::Gzip => {
                let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
                let _ = encoder.write_all(data);
                encoder.finish().unwrap_or_default()
            }
        }
    }
}

/// Compressed bodies by file name and encoding; `None` where compressing did not help.
type Packed = HashMap<(String, Encoding), Option<Arc<Vec<u8>>>>;

/// Compressed files by name and encoding. The bundle is fixed, so this stays small.
static COMPRESSED: LazyLock<Mutex<Packed>> = LazyLock::new(Default::default);

/// The cache, also after a thread panicked while it held the lock: the entries are complete.
fn cache() -> MutexGuard<'static, Packed> {
    COMPRESSED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether compressing a file of this type pays off. Photos and woff2 fonts are compressed
/// already.
fn compressible(mime: &str) -> bool {
    mime.starts_with("text/")
        || matches!(
            mime,
            "application/javascript"
                | "application/json"
                | "application/wasm"
                | "image/svg+xml"
                | "image/x-icon"
                | "image/vnd.microsoft.icon"
                | "font/otf"
                | "font/ttf"
        )
}

/// Whether the name of a file holds a content hash, as the files that `dx` bundles do
/// (`app-dxh3769814393832c2a.css`).
fn has_content_hash(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.split_once("-dxh").is_some_and(|(_, rest)| {
        let digits = rest.chars().take_while(char::is_ascii_hexdigit).count();
        digits >= 8 && rest[digits..].starts_with('.')
    })
}

/// The compressed form of a file, made once. `None`: it is not smaller, send it as it is.
async fn compressed(path: &str, data: &[u8], encoding: Encoding) -> Option<Arc<Vec<u8>>> {
    let key = (path.to_string(), encoding);
    if let Some(found) = cache().get(&key) {
        return found.clone();
    }
    let owned = data.to_vec();
    // An empty result means that compressing failed.
    let packed = tokio::task::spawn_blocking(move || encoding.compress(&owned))
        .await
        .unwrap_or_default();
    let result = (!packed.is_empty() && packed.len() < data.len()).then(|| Arc::new(packed));
    cache().insert(key, result.clone());
    result
}

/// Compresses every file that is worth it, so that the first visitor does not wait for brotli.
/// Meant to run in the background at start; requests that come earlier compress for themselves.
pub async fn warm_up() {
    let names: Vec<String> = Asset::iter().map(|name| name.into_owned()).collect();
    warm(names).await;
}

async fn warm(names: impl IntoIterator<Item = String>) {
    for name in names {
        let Some(file) = Asset::get(&name) else {
            continue;
        };
        let guessed = mime_guess::from_path(&name).first_or_octet_stream();
        if compressible(guessed.essence_str()) {
            for encoding in [Encoding::Brotli, Encoding::Gzip] {
                compressed(&name, &file.data, encoding).await;
            }
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Whether the browser already holds this version: one of the tags in `If-None-Match` is `etag`.
fn is_cached(headers: &HeaderMap, etag: &str) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .any(|tag| {
            let tag = tag.trim();
            tag == "*" || tag.strip_prefix("W/").unwrap_or(tag) == etag
        })
}

/// Serves the web app. A request without a sign-in is redirected to `/auth`, and comes back to the page afterwards. Existing files are served with their MIME type, compressed if the browser accepts it. Other paths without a dot return the index page, so the app's own routes work after a reload. A missing file with an extension answers `404`.
pub async fn static_handler(_session: Session<IdClaims>, uri: Uri, headers: HeaderMap) -> Response {
    respond(uri.path().trim_start_matches('/'), &headers).await
}

/// The answer for a path (without the leading slash), once the sign-in is settled.
async fn respond(path: &str, request: &HeaderMap) -> Response {
    let path = if path.is_empty() { INDEX_HTML } else { path };
    if let Some(file) = Asset::get(path) {
        return serve(path, file, request).await;
    }
    match Asset::get(INDEX_HTML) {
        // The app's own routes: no dot in the name, so it is not a missing file.
        Some(index) if !path.contains('.') => serve(INDEX_HTML, index, request).await,
        _ => (StatusCode::NOT_FOUND, "404").into_response(),
    }
}

/// Sends one embedded file, with its type, cache rules and the best encoding that the browser
/// accepts.
async fn serve(path: &str, file: EmbeddedFile, request: &HeaderMap) -> Response {
    let guessed = mime_guess::from_path(path).first_or_octet_stream();
    let mime = guessed.essence_str();
    let content_type = if mime == "text/html" {
        "text/html; charset=utf-8"
    } else {
        mime
    };
    let wanted = compressible(mime)
        .then(|| Encoding::negotiate(request))
        .flatten();
    // A file that does not shrink goes out as it is, whatever the browser accepts.
    let packed = match wanted {
        Some(encoding) => compressed(path, &file.data, encoding)
            .await
            .map(|body| (encoding, body)),
        None => None,
    };

    let tag = hex(&file.metadata.sha256_hash());
    let etag = match &packed {
        Some((encoding, _)) => format!("\"{tag}-{}\"", encoding.label()),
        None => format!("\"{tag}\""),
    };
    let cache_control = if has_content_hash(path) {
        IMMUTABLE
    } else {
        REVALIDATE
    };
    let mut headers: Vec<(header::HeaderName, String)> = vec![
        (header::CONTENT_TYPE, content_type.to_string()),
        (header::ETAG, etag.clone()),
        (header::CACHE_CONTROL, cache_control.to_string()),
    ];
    if compressible(mime) {
        headers.push((header::VARY, "Accept-Encoding".to_string()));
    }
    if let Some((encoding, _)) = &packed {
        headers.push((header::CONTENT_ENCODING, encoding.label().to_string()));
    }

    if is_cached(request, &etag) {
        return (StatusCode::NOT_MODIFIED, AppendHeaders(headers), ()).into_response();
    }
    match packed {
        // A plain `Body` adds no content type of its own, unlike a `Vec<u8>`.
        Some((_, body)) => {
            (AppendHeaders(headers), Body::from(body.as_ref().clone())).into_response()
        }
        None => (AppendHeaders(headers), Body::from(file.data.into_owned())).into_response(),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;
    use axum::{
        Router,
        body::Body,
        http::{Request, StatusCode, header},
        routing::get,
    };
    use axum_oidc_auth::login::{LoginConfig, OidcLoginLayer};
    use tower::ServiceExt;

    #[tokio::test]
    async fn a_page_without_a_session_goes_to_the_sign_in_and_comes_back() {
        let config = LoginConfig::new(
            "https://idp.example",
            "t-rex",
            "http://localhost:8080/auth/callback",
            "0123456789abcdef0123456789abcdef",
        )
        .unwrap();
        let app = Router::new()
            .fallback(get(static_handler))
            .layer(OidcLoginLayer::<IdClaims>::new(config));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/entries")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SEE_OTHER);
        assert_eq!(
            response.headers()[header::LOCATION],
            "/auth?return_to=%2Fentries"
        );
    }

    fn header_of(response: &Response, name: header::HeaderName) -> Option<String> {
        response
            .headers()
            .get(name)
            .map(|value| value.to_str().unwrap().to_string())
    }

    async fn body_of(response: Response) -> Vec<u8> {
        axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec()
    }

    fn accepting(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::ACCEPT_ENCODING, value.parse().unwrap());
        headers
    }

    fn embedded(suffix: &str) -> String {
        Asset::iter()
            .find(|name| name.ends_with(suffix))
            .expect("the bundle holds a file of this type")
            .to_string()
    }

    #[tokio::test]
    async fn the_root_and_the_apps_own_routes_get_the_index_page() {
        let index = Asset::get(INDEX_HTML).unwrap().data;
        for path in ["", "index.html", "entries", "some/client/route"] {
            let response = respond(path, &HeaderMap::new()).await;
            assert_eq!(response.status(), StatusCode::OK, "{path}");
            assert_eq!(
                header_of(&response, header::CONTENT_TYPE).as_deref(),
                Some("text/html; charset=utf-8")
            );
            assert_eq!(body_of(response).await, index.as_ref(), "{path}");
        }
    }

    #[tokio::test]
    async fn a_missing_file_with_an_extension_is_404() {
        let response = respond("does-not-exist.js", &HeaderMap::new()).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(body_of(response).await, b"404");
    }

    #[tokio::test]
    async fn an_embedded_stylesheet_has_its_mime_type() {
        let path = embedded(".css");
        let response = respond(&path, &HeaderMap::new()).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            header_of(&response, header::CONTENT_TYPE).as_deref(),
            Some("text/css")
        );
        assert_eq!(
            body_of(response).await,
            Asset::get(&path).unwrap().data.as_ref()
        );
    }

    #[test]
    fn only_names_with_a_content_hash_count_as_hashed() {
        assert!(has_content_hash("assets/app-dxh3769814393832c2a.css"));
        assert!(has_content_hash("assets/webapp_bg-dxh1b31944172dde5b.wasm"));
        assert!(!has_content_hash("index.html"));
        assert!(!has_content_hash("wasm/webapp_bg.wasm"));
        assert!(
            !has_content_hash("assets/app-dxh12.css"),
            "a hash is at least 8 digits"
        );
        assert!(!has_content_hash("assets/app-dxhzzzzzzzzzz.css"));
        assert!(
            !has_content_hash("assets/app-dxh3769814393832c2a"),
            "no extension"
        );
    }

    #[test]
    fn the_best_accepted_encoding_wins() {
        let best = |value: &str| Encoding::negotiate(&accepting(value));
        assert_eq!(Encoding::negotiate(&HeaderMap::new()), None);
        assert_eq!(best("gzip, deflate"), Some(Encoding::Gzip));
        assert_eq!(best("gzip, deflate, br, zstd"), Some(Encoding::Brotli));
        assert_eq!(best("BR;q=1.0"), Some(Encoding::Brotli));
        assert_eq!(best("br;q=0, gzip"), Some(Encoding::Gzip));
        assert_eq!(best("br;q=0, gzip;q=0"), None);
        assert_eq!(best("identity"), None);
    }

    #[tokio::test]
    async fn the_wasm_is_sent_as_brotli_and_decodes_to_the_original() {
        let path = embedded(".wasm");
        let response = respond(&path, &accepting("gzip, br")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            header_of(&response, header::CONTENT_ENCODING).as_deref(),
            Some("br")
        );
        assert_eq!(
            header_of(&response, header::VARY).as_deref(),
            Some("Accept-Encoding")
        );
        assert_eq!(
            header_of(&response, header::CONTENT_TYPE).as_deref(),
            Some("application/wasm")
        );
        let packed = body_of(response).await;
        let original = Asset::get(&path).unwrap().data;
        assert!(
            packed.len() < original.len() / 2,
            "{} of {}",
            packed.len(),
            original.len()
        );
        let mut unpacked = Vec::new();
        brotli::BrotliDecompress(&mut packed.as_slice(), &mut unpacked).unwrap();
        assert_eq!(unpacked, original.as_ref());
    }

    #[tokio::test]
    async fn the_wasm_is_sent_as_gzip_when_that_is_all_the_browser_takes() {
        let path = embedded(".wasm");
        let response = respond(&path, &accepting("gzip")).await;
        assert_eq!(
            header_of(&response, header::CONTENT_ENCODING).as_deref(),
            Some("gzip")
        );
        let packed = body_of(response).await;
        let mut unpacked = Vec::new();
        flate2::read::GzDecoder::new(packed.as_slice())
            .read_to_end(&mut unpacked)
            .unwrap();
        assert_eq!(unpacked, Asset::get(&path).unwrap().data.as_ref());
    }

    #[tokio::test]
    async fn without_accept_encoding_the_file_goes_out_as_it_is() {
        let path = embedded(".wasm");
        let response = respond(&path, &HeaderMap::new()).await;
        assert_eq!(header_of(&response, header::CONTENT_ENCODING), None);
        assert_eq!(
            body_of(response).await,
            Asset::get(&path).unwrap().data.as_ref()
        );
    }

    #[tokio::test]
    async fn the_favicon_is_compressed_because_it_shrinks_to_a_third() {
        let path = embedded(".ico");
        let response = respond(&path, &accepting("br")).await;
        assert_eq!(
            header_of(&response, header::CONTENT_ENCODING).as_deref(),
            Some("br")
        );
        assert!(body_of(response).await.len() * 2 < Asset::get(&path).unwrap().data.len());
    }

    #[tokio::test]
    async fn hashed_files_are_kept_privately_for_a_year_and_the_page_is_revalidated() {
        // The files are served to signed-in users only, so a shared cache must not keep them.
        let hashed = respond(&embedded(".wasm"), &HeaderMap::new()).await;
        assert_eq!(
            header_of(&hashed, header::CACHE_CONTROL).as_deref(),
            Some("private, max-age=31536000, immutable")
        );
        for path in ["", "index.html", "entries"] {
            let response = respond(path, &HeaderMap::new()).await;
            assert_eq!(
                header_of(&response, header::CACHE_CONTROL).as_deref(),
                Some("no-cache"),
                "{path:?}"
            );
        }
    }

    #[tokio::test]
    async fn a_browser_that_holds_the_current_version_gets_304() {
        let path = embedded(".wasm");
        let first = respond(&path, &accepting("br")).await;
        let etag = header_of(&first, header::ETAG).expect("an ETag");
        let mut headers = accepting("br");
        headers.insert(header::IF_NONE_MATCH, etag.parse().unwrap());
        let again = respond(&path, &headers).await;
        assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(header_of(&again, header::ETAG), Some(etag.clone()));
        assert!(body_of(again).await.is_empty());
        // A tag for another encoding or another version is no match.
        let mut other = accepting("gzip");
        other.insert(header::IF_NONE_MATCH, etag.parse().unwrap());
        assert_eq!(respond(&path, &other).await.status(), StatusCode::OK);
        let mut stale = HeaderMap::new();
        stale.insert(header::IF_NONE_MATCH, "\"0000\"".parse().unwrap());
        assert_eq!(respond(&path, &stale).await.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn warming_up_compresses_the_files_ahead_of_the_requests() {
        let css = embedded(".css");
        let key = |encoding| (css.clone(), encoding);
        warm([css.clone(), "does-not-exist.js".to_string()]).await;
        let cache = cache();
        assert!(cache.contains_key(&key(Encoding::Brotli)));
        assert!(cache.contains_key(&key(Encoding::Gzip)));
        assert!(!cache.keys().any(|(name, _)| name == "does-not-exist.js"));
    }

    #[tokio::test]
    async fn warm_up_compresses_the_wasm_and_the_other_files_worth_it() {
        warm_up().await;
        let wasm = embedded(".wasm");
        let cache = cache();
        for encoding in [Encoding::Brotli, Encoding::Gzip] {
            let packed = cache.get(&(wasm.clone(), encoding)).expect("compressed");
            assert!(packed.is_some(), "the wasm shrinks with {encoding:?}");
        }
    }

    #[tokio::test]
    async fn a_file_that_does_not_shrink_is_not_replaced_by_its_compressed_form() {
        // Pseudo-random bytes do not compress.
        let mut state: u32 = 1;
        let data: Vec<u8> = (0..4096)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 24) as u8
            })
            .collect();
        for encoding in [Encoding::Brotli, Encoding::Gzip] {
            assert!(compressed("random.bin", &data, encoding).await.is_none());
            // The answer is kept, so the next request does not try again.
            let key = ("random.bin".to_string(), encoding);
            assert_eq!(cache().get(&key), Some(&None));
        }
    }
}
