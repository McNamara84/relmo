//! The same build has to work under every path, behind a proxy and without one.

use std::path::PathBuf;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use relmo_server::{Settings, app, check_health};
use tower::ServiceExt;

fn build(name: &str, base_path: Option<&str>) -> Router {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let web_dir = std::env::temp_dir().join(format!("relmo-test-{}-{name}", std::process::id()));
    std::fs::create_dir_all(web_dir.join("app-1")).unwrap();
    std::fs::write(web_dir.join("build.json"), r#"{"assets":"app-1"}"#).unwrap();
    std::fs::write(web_dir.join("app-1/relmo.css"), "body{}").unwrap();
    std::fs::create_dir_all(web_dir.join("help")).unwrap();
    std::fs::write(web_dir.join("help/guide.html"), "<h2>Introduction</h2>").unwrap();
    let storage_dir = web_dir.join("storage");
    app(Settings {
        base_path: base_path.map(|path| path.parse().unwrap()),
        web_dir,
        cache_dir: storage_dir.join("cache"),
        drafts_dir: storage_dir.join("drafts"),
        storage_dir,
        lang_dir: root.join("lang"),
        data_dir: root.join("data"),
        ..Settings::default()
    })
    .unwrap()
}

async fn fetch(
    app: &Router,
    path: &str,
    prefix: Option<&str>,
) -> (StatusCode, String, header::HeaderMap) {
    let mut request = Request::get(path);
    if let Some(prefix) = prefix {
        request = request.header("X-Forwarded-Prefix", prefix);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        String::from_utf8_lossy(&bytes).into_owned(),
        parts.headers,
    )
}

#[tokio::test]
async fn proxy_names_the_path() {
    let app = build("proxy", None);
    for prefix in ["/relmo", "/relmo-msl", "/relmo-gem/"] {
        let (status, page, headers) = fetch(&app, "/", Some(prefix)).await;
        assert_eq!(status, StatusCode::OK);
        let base = format!(r#"<base href="{}/">"#, prefix.trim_end_matches('/'));
        assert!(page.contains(&base), "{prefix}");
        assert_eq!(headers[header::VARY], "x-forwarded-prefix");
    }
    let (_, page, _) = fetch(&app, "/", Some("//evil.example")).await;
    assert!(page.contains(r#"<base href="/">"#));
}

#[tokio::test]
async fn configured_path_works_with_and_without_stripping() {
    let app = build("configured", Some("/relmo"));
    for path in ["/relmo/", "/"] {
        let (status, page, _) = fetch(&app, path, Some("/other")).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(page.contains(r#"<base href="/relmo/">"#), "{path}");
    }
    for path in [
        "/relmo/lang/de.json",
        "/lang/de.json",
        "/relmo/app-1/relmo.css",
    ] {
        assert_eq!(fetch(&app, path, None).await.0, StatusCode::OK, "{path}");
    }
    let (status, _, headers) = fetch(&app, "/relmo", None).await;
    assert_eq!(status, StatusCode::PERMANENT_REDIRECT);
    assert_eq!(headers[header::LOCATION], "/relmo/");
    assert_eq!(
        fetch(&app, "/relmo-msl/", None).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn guide_and_privacy_policy_have_their_own_addresses() {
    let app = build("texts", Some("/relmo"));
    for path in ["/relmo/guide", "/guide", "/relmo/privacy"] {
        let (status, page, _) = fetch(&app, path, None).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(page.contains(r#"<base href="/relmo/">"#), "{path}");
    }
    let (_, text, headers) = fetch(&app, "/relmo/help/guide.html", None).await;
    assert_eq!(text, "<h2>Introduction</h2>");
    // A new version of the text has to appear without a new address.
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
    let (status, ..) = fetch(&app, "/relmo/somewhere", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn sign_of_life_answers_like_elmo() {
    let app = build("alive", Some("/relmo"));
    let (status, body, headers) = fetch(&app, "/relmo/api/v2/general/alive", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "application/json");
    assert_eq!(body, r#"{"message":"I'm still alive..."}"#);
}

#[tokio::test]
async fn files_carry_cache_and_security_headers() {
    let app = build("headers", None);
    let (_, _, headers) = fetch(&app, "/app-1/relmo.css", None).await;
    assert_eq!(
        headers[header::CACHE_CONTROL],
        "public, max-age=31536000, immutable"
    );
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    let (_, _, headers) = fetch(&app, "/lang/de.json", None).await;
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
    assert_eq!(headers[header::X_FRAME_OPTIONS], "SAMEORIGIN");
    assert_eq!(
        fetch(&app, "/lang/../Cargo.toml", None).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn the_page_only_runs_its_own_scripts() {
    let app = build("policy", Some("/relmo"));
    let mut nonces = Vec::new();
    for _ in 0..2 {
        let (_, body, headers) = fetch(&app, "/relmo/", None).await;
        let policy = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
        let (_, rest) = policy.split_once("script-src 'nonce-").unwrap();
        let nonce = rest.split('\'').next().unwrap().to_owned();
        assert!(body.contains(&format!(r#"<script nonce="{nonce}">"#)));
        nonces.push(nonce);
    }
    assert_ne!(nonces[0], nonces[1]);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_health_check_notices_a_dead_server() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(axum::serve(listener, build("health", Some("/relmo"))).into_future());
    assert_eq!(check_health(address), Ok(()));
    server.abort();
    let _ = server.await;
    assert!(check_health(address).is_err());
}
