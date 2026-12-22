//! Saves the form while somebody fills it in. A draft belongs to a browser.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::failure;
use crate::drafts::{Draft, Missing};
use crate::server::Server;
use crate::session::SessionId;
use crate::storage;

/// Enough for thousands of coverages. Drafts contain no files.
const LARGEST_DRAFT: usize = 10 * 1024 * 1024;

const NOT_CACHED: [(header::HeaderName, &str); 1] =
    [(header::CACHE_CONTROL, "no-store, no-cache, must-revalidate")];

pub fn routes() -> Router<Arc<Server>> {
    Router::new()
        .route("/drafts", post(create))
        .route("/drafts/session/latest", get(latest))
        .route("/drafts/{id}", get(read).put(update).delete(delete))
        .layer(DefaultBodyLimit::max(LARGEST_DRAFT))
}

/// The answer to everything that saves a draft.
fn saved(status: StatusCode, draft: &Draft) -> Response {
    let answer = json!({
        "id": draft.id,
        "updatedAt": draft.updated_at,
        "checksum": draft.checksum,
    });
    (status, NOT_CACHED, Json(answer)).into_response()
}

fn found(draft: &Draft) -> Response {
    let answer = json!({
        "id": draft.id,
        "updatedAt": draft.updated_at,
        "payload": draft.payload,
        "checksum": draft.checksum,
    });
    (NOT_CACHED, Json(answer)).into_response()
}

fn refused(status: StatusCode, message: &str) -> Response {
    (NOT_CACHED, failure(status, message)).into_response()
}

fn nothing() -> Response {
    (StatusCode::NO_CONTENT, NOT_CACHED).into_response()
}

/// The content that the browser sent. It has to be an object or a list.
fn payload(body: &[u8]) -> Result<Value, Response> {
    #[derive(Deserialize)]
    struct Body {
        payload: Value,
    }
    serde_json::from_slice::<Body>(body)
        .ok()
        .map(|body| body.payload)
        .filter(|payload| payload.is_object() || payload.is_array())
        .ok_or_else(|| refused(StatusCode::UNPROCESSABLE_ENTITY, "Invalid payload"))
}

fn check(id: &str) -> Result<(), Response> {
    if storage::is_id(id) {
        Ok(())
    } else {
        Err(refused(StatusCode::BAD_REQUEST, "Missing draft id"))
    }
}

fn not_saved(error: std::io::Error) -> Response {
    tracing::error!("cannot save a draft: {error}");
    refused(StatusCode::INTERNAL_SERVER_ERROR, "Failed to persist draft")
}

async fn create(
    State(server): State<Arc<Server>>,
    owner: SessionId,
    body: Bytes,
) -> Result<Response, Response> {
    let draft = server
        .drafts
        .create(&owner, payload(&body)?)
        .map_err(not_saved)?;
    Ok(saved(StatusCode::CREATED, &draft))
}

async fn update(
    State(server): State<Arc<Server>>,
    owner: SessionId,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<Response, Response> {
    check(&id)?;
    let (draft, is_new) = server
        .drafts
        .update(&owner, &id, payload(&body)?)
        .map_err(not_saved)?;
    let status = if is_new {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok(saved(status, &draft))
}

async fn read(
    State(server): State<Arc<Server>>,
    owner: SessionId,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    check(&id)?;
    Ok(match server.drafts.get(&owner, &id) {
        Ok(draft) => found(&draft),
        Err(Missing::Foreign) => refused(StatusCode::FORBIDDEN, "Forbidden"),
        Err(Missing::Unknown) => nothing(),
    })
}

async fn latest(State(server): State<Arc<Server>>, owner: SessionId) -> Response {
    let latest = server.drafts.latest(&owner);
    latest.as_ref().map_or_else(nothing, found)
}

async fn delete(
    State(server): State<Arc<Server>>,
    owner: SessionId,
    Path(id): Path<String>,
) -> Result<Response, Response> {
    check(&id)?;
    Ok(match server.drafts.delete(&owner, &id) {
        Ok(()) => nothing(),
        Err(_) => refused(StatusCode::NOT_FOUND, "Draft not found"),
    })
}
