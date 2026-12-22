//! The API of ELMO under `/api/v2`. ERNIE and scripts of the curators use it, so
//! addresses, status codes and fields stay the same.

mod admin;
mod datasets;
mod drafts;
mod identifiers;
mod licenses;
mod thesauri;
mod vocabularies;

use std::sync::Arc;

use axum::extract::{FromRequestParts, Path};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get};
use axum::{Json, Router};
use serde_json::json;
use tower_http::compression::CompressionLayer;

use crate::base_path::BasePath;
use crate::server::Server;
use crate::session;

type Query = axum::extract::Query<std::collections::HashMap<String, String>>;

const NO_STORE: (header::HeaderName, &str) = (header::CACHE_CONTROL, "no-store");

pub fn router(base_path: &Option<BasePath>) -> Router<Arc<Server>> {
    let version_2 = Router::new()
        .route("/general/alive", get(alive))
        .merge(admin::routes())
        .merge(datasets::routes())
        .merge(drafts::routes().layer(from_fn_with_state(
            base_path.clone(),
            session::remember_browser,
        )))
        .merge(identifiers::routes())
        .merge(licenses::routes())
        .merge(thesauri::routes())
        .merge(vocabularies::routes())
        .method_not_allowed_fallback(|| async {
            failure(StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed")
        })
        .layer(CompressionLayer::new());
    Router::new()
        .nest("/api/v2", version_2)
        .route("/api", any(|| unknown(Path(String::new()))))
        .route("/api/{*path}", any(unknown))
}

async fn alive() -> impl IntoResponse {
    Json(json!({ "message": "I'm still alive..." }))
}

async fn unknown(Path(path): Path<String>) -> Response {
    let version = path.split('/').next().unwrap_or_default();
    let number = version.strip_prefix('v').unwrap_or_default();
    let is_number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    let message = if is_number && number != "2" {
        "API version not found"
    } else {
        "Not Found"
    };
    failure(StatusCode::NOT_FOUND, message)
}

fn failure(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(json!({ "error": message.into() }))).into_response()
}

/// A text that is JSON already.
fn raw_json(json: String) -> Response {
    let content_type = HeaderValue::from_static("application/json");
    ([(header::CONTENT_TYPE, content_type)], json).into_response()
}

/// Proves that the request contains the key of an administrator.
struct Administrator;

impl FromRequestParts<Arc<Server>> for Administrator {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        server: &Arc<Server>,
    ) -> Result<Self, Self::Rejection> {
        let sent = parts.headers.get("x-api-key");
        let sent = sent.and_then(|key| key.to_str().ok());
        match (&server.api_key, sent) {
            (Some(key), Some(sent)) if session::is_equal(&key.0, sent) => Ok(Self),
            _ => Err(failure(
                StatusCode::UNAUTHORIZED,
                "Invalid or missing API key",
            )),
        }
    }
}
