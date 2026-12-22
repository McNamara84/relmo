//! Web server of RELMO.
//!
//! In this stage it delivers the form, the translations and the vocabularies.
//! The API under `/api/v2` follows in the next stage; only the sign of life that
//! ELMO offers there already exists.

mod base_path;
mod page;
mod settings;

use std::path::Path;
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::{Json, Router};
use relmo_core::config::ClientConfig;
use tower::Layer;
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

pub use base_path::BasePath;
pub use settings::Settings;

struct Page {
    base_path: Option<BasePath>,
    assets: String,
    config: ClientConfig,
}

/// Builds the service. Fails if the web build or the translations are missing.
pub fn app(settings: Settings) -> Result<Router, String> {
    let assets = read_assets_name(&settings.web_dir)?;
    let page = Arc::new(Page {
        base_path: settings.base_path.clone(),
        config: ClientConfig {
            variant: settings.variant,
            instance_title: settings.instance_title,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            languages: read_languages(&settings.lang_dir)?,
            maps_api_key: settings.maps_api_key,
            maps_map_id: settings.maps_map_id,
        },
        assets: assets.clone(),
    });

    // The name of the build directory contains a hash, so its files never change.
    let build = Router::new()
        .fallback_service(
            ServeDir::new(settings.web_dir.join(&assets))
                .precompressed_br()
                .precompressed_gzip(),
        )
        .layer(cache("public, max-age=31536000, immutable"));
    let revalidated = |directory| {
        Router::new()
            .fallback_service(ServeDir::new(directory))
            .layer(cache("no-cache"))
            .layer(CompressionLayer::new())
    };

    let routes = Router::new()
        .route("/", get(index))
        .route("/api/v2/general/alive", get(alive))
        .nest(&format!("/{assets}"), build)
        .nest("/lang", revalidated(settings.lang_dir))
        .nest("/data", revalidated(settings.data_dir))
        .nest("/icons", revalidated(settings.web_dir.join("icons")))
        .nest("/logos", revalidated(settings.web_dir.join("logos")))
        .with_state(page)
        .layer(security_header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(security_header(header::X_FRAME_OPTIONS, "SAMEORIGIN"))
        .layer(security_header(
            header::REFERRER_POLICY,
            "strict-origin-when-cross-origin",
        ))
        .layer(TraceLayer::new_for_http());

    // The base path has to disappear before routing, so this wraps the router.
    let base_path = settings.base_path.unwrap_or_default();
    let stripped = middleware::from_fn_with_state(base_path, strip_base_path).layer(routes);
    Ok(Router::new().fallback_service(stripped))
}

fn cache(value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(header::CACHE_CONTROL, HeaderValue::from_static(value))
}

fn security_header(
    name: header::HeaderName,
    value: &'static str,
) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value))
}

/// Lets the server answer `/relmo/…` directly as well as behind a proxy that
/// already removed the prefix, such as ELMO's Traefik rule.
async fn strip_base_path(
    State(base_path): State<BasePath>,
    mut request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if base_path.lacks_slash(path) {
        return Redirect::permanent(base_path.as_str()).into_response();
    }
    if let Some(rest) = base_path.strip(path) {
        let rest = match request.uri().query() {
            Some(query) => format!("{rest}?{query}"),
            None => rest.to_owned(),
        };
        if let Ok(uri) = rest.parse::<Uri>() {
            *request.uri_mut() = uri;
        }
    }
    next.run(request).await
}

async fn index(State(page): State<Arc<Page>>, headers: HeaderMap) -> impl IntoResponse {
    let base_path = page.base_path.clone().or_else(|| {
        headers
            .get("x-forwarded-prefix")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse().ok())
    });
    let html = page::render(&base_path.unwrap_or_default(), &page.assets, &page.config);
    (
        [
            (header::CACHE_CONTROL, "no-cache"),
            (header::VARY, "x-forwarded-prefix"),
        ],
        Html(html),
    )
}

/// Same address and answer as in ELMO.
async fn alive() -> impl IntoResponse {
    (
        StatusCode::OK,
        Json(serde_json::json!({ "message": "I'm still alive..." })),
    )
}

/// `npm run build` writes the name of its output directory into `dist/build.json`.
fn read_assets_name(web_dir: &Path) -> Result<String, String> {
    #[derive(serde::Deserialize)]
    struct Build {
        assets: String,
    }

    let path = web_dir.join("build.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("{}: {error}. Run \"npm run build\" first.", path.display()))?;
    let build: Build =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(build.assets)
}

/// Every `lang/xx.json` becomes a language in the menu, as in ELMO.
fn read_languages(lang_dir: &Path) -> Result<Vec<String>, String> {
    let entries =
        std::fs::read_dir(lang_dir).map_err(|error| format!("{}: {error}", lang_dir.display()))?;
    let mut languages: Vec<String> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let is_json = path
                .extension()
                .is_some_and(|extension| extension == "json");
            let name = path.file_stem()?.to_str()?;
            is_json.then(|| name.to_owned())
        })
        .collect();
    languages.sort();
    if languages.is_empty() {
        return Err(format!("{}: no language files", lang_dir.display()));
    }
    Ok(languages)
}
