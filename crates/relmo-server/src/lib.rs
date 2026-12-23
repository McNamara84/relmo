//! Web server of RELMO.
//!
//! It delivers the form, the translations and the vocabularies, offers the API of ELMO
//! under `/api/v2`, keeps drafts and sends submissions to the curators.

mod api;
mod base_path;
mod catalogues;
mod doi;
mod drafts;
mod ernie;
mod form;
mod gravity;
mod health;
mod housekeeping;
mod keywords;
mod mail;
mod page;
mod seeds;
mod server;
mod session;
mod settings;
mod storage;
mod submissions;
mod upstream;

use std::convert::Infallible;
use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::get;
use relmo_core::config::ClientConfig;
use tower::{Layer, Service};
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

pub use base_path::BasePath;
pub use ernie::Access;
pub use health::check_health;
pub use mail::{Delivery, Security, Smtp};
use server::Server;
pub use session::Limits;
pub use settings::{Secret, Settings};
pub use upstream::Services;

struct Page {
    base_path: Option<BasePath>,
    assets: String,
    config: ClientConfig,
}

/// Builds the service. Fails if the web build or the translations are missing.
///
/// Has to be called inside a Tokio runtime, because it starts the housekeeping.
pub fn app(settings: Settings) -> Result<Router, String> {
    let server = Arc::new(Server::new(&settings)?);
    server
        .catalogues
        .remove_outdated_vocabulary(&server.data_dir);
    if settings.housekeeping {
        tokio::spawn(housekeeping::run(server.clone()));
    }
    if settings.fetch_lists {
        let server = server.clone();
        tokio::spawn(async move { server.catalogues.keep_current(&server.data_dir).await });
    }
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
            institutions_as_contact: settings.institutions_as_contact,
            funders_from_ror: settings.funders_from_ror,
            submission_address: settings
                .submission_address
                .as_ref()
                .map(ToString::to_string),
            gem_url: settings.gem_url,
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
    let revalidated = |directory| compressed(ServeDir::new(directory));
    // Lists that were updated while the server runs replace those that come with it.
    let data = compressed(
        ServeDir::new(server.catalogues.public_directory())
            .fallback(ServeDir::new(&settings.data_dir)),
    );

    let routes = Router::new()
        .route("/", get(index))
        // The same page. The user interface decides by the address what it shows.
        .route("/guide", get(index))
        .route("/privacy", get(index))
        .nest(&format!("/{assets}"), build)
        .nest("/lang", revalidated(settings.lang_dir))
        .nest("/data", data)
        .nest("/help", revalidated(settings.web_dir.join("help")))
        .nest("/icons", revalidated(settings.web_dir.join("icons")))
        .nest("/logos", revalidated(settings.web_dir.join("logos")))
        .with_state(page)
        .merge(
            api::router(&settings.base_path)
                .merge(form::routes(&settings.base_path))
                .with_state(server),
        )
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

/// Files that the browser keeps, but only uses after asking whether they have changed.
fn compressed<State, Files>(files: Files) -> Router<State>
where
    State: Clone + Send + Sync + 'static,
    Files: Service<Request, Error = Infallible> + Clone + Send + Sync + 'static,
    Files::Response: IntoResponse,
    Files::Future: Send + 'static,
{
    Router::new()
        .fallback_service(files)
        .layer(cache("no-cache"))
        .layer(CompressionLayer::new())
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
    let nonce = storage::random_id();
    let base_path = base_path.unwrap_or_default();
    let html = page::render(&base_path, &page.assets, &page.config, &nonce);
    let policy = page::policy(&nonce, page.config.maps_api_key.is_some());
    (
        [
            (header::CACHE_CONTROL, "no-cache".to_owned()),
            (header::VARY, "x-forwarded-prefix".to_owned()),
            (header::CONTENT_SECURITY_POLICY, policy),
        ],
        Html(html),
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
