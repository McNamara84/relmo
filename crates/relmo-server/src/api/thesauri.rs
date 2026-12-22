//! Large vocabularies for keywords.

use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use serde_json::{Value, json};

use super::{NO_STORE, Query, failure, raw_json};
use crate::ernie::List;
use crate::server::Server;

/// Name in the list of what is available, name in the address, and the list itself.
const THESAURI: [(&str, &str, List); 5] = [
    (
        "science_keywords",
        "gcmd-science-keywords",
        List::ScienceKeywords,
    ),
    ("platforms", "gcmd-platforms", List::Platforms),
    ("instruments", "gcmd-instruments", List::InstrumentKeywords),
    (
        "chronostratigraphy",
        "chronostrat-timescale",
        List::Chronostratigraphy,
    ),
    ("gemet", "gemet", List::Gemet),
];

pub fn routes() -> Router<Arc<Server>> {
    Router::new()
        .route("/vocabs/thesauri/availability", get(availability))
        .route("/vocabs/thesauri/{name}", get(thesaurus))
}

async fn availability(State(server): State<Arc<Server>>) -> Response {
    let Some(ernie) = &server.ernie else {
        let answer = failure(
            StatusCode::SERVICE_UNAVAILABLE,
            "Thesauri availability currently unavailable",
        );
        return ([NO_STORE], answer).into_response();
    };
    let mut availability = ernie.read::<Value>(List::ThesauriAvailability).await;
    if let Some(availability) = &mut availability {
        // ERNIE also offers thesauri that it then does not have.
        for (key, _, list) in THESAURI {
            let state = &mut availability[key]["available"];
            if *state == json!(true) && !ernie.has(list).await {
                *state = json!(false);
            }
        }
    }
    let availability = availability.unwrap_or_else(|| {
        let thesaurus = |name: &str, is_available: bool| {
            json!({ "available": is_available, "displayName": name })
        };
        json!({
            "science_keywords": thesaurus("GCMD Science Keywords", true),
            "platforms": thesaurus("GCMD Platforms", true),
            "instruments": thesaurus("GCMD Instruments", true),
            "chronostratigraphy": thesaurus("ICS Chronostratigraphy", false),
            "gemet": thesaurus("GEMET Thesaurus", false),
        })
    });
    ([NO_STORE], Json(availability)).into_response()
}

async fn thesaurus(
    State(server): State<Arc<Server>>,
    Path(name): Path<String>,
    query: Query,
    headers: HeaderMap,
) -> Response {
    let known = THESAURI.iter().find(|(_, file, _)| *file == name);
    let Some((_, _, list)) = known.copied() else {
        return failure(StatusCode::NOT_FOUND, "Not Found");
    };
    let is_probe = query.get("probe").is_some_and(|probe| probe == "1");
    let snapshot = match &server.ernie {
        Some(ernie) => ernie.get(list).await,
        None => None,
    };
    let Some(snapshot) = snapshot else {
        // A probe only asks. A 503 would show up as an error in the browser's console.
        let status = if is_probe {
            StatusCode::OK
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        };
        let message = format!("Thesaurus vocabulary '{name}' currently unavailable");
        return failure(status, message);
    };
    if is_probe {
        return Json(json!({ "available": true })).into_response();
    }

    // The browser keeps these megabytes and only asks whether they have changed.
    let version = format!("W/\"{}\"", snapshot.last_updated().as_microsecond());
    let caching = [
        (header::ETAG, version.clone()),
        (header::CACHE_CONTROL, "no-cache".to_owned()),
    ];
    let known = headers.get(header::IF_NONE_MATCH);
    if known.is_some_and(|known| known.as_bytes() == version.as_bytes()) {
        return (StatusCode::NOT_MODIFIED, caching).into_response();
    }
    (caching, raw_json(snapshot.json().to_owned())).into_response()
}
