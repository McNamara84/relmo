//! What the form asks about DOIs, other identifiers and organisations.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{NO_STORE, Query, failure};
use crate::doi::{Detection, DetectionError, LookupError};
use crate::ernie::List;
use crate::seeds::SEEDS;
use crate::server::Server;

pub fn routes() -> Router<Arc<Server>> {
    Router::new()
        .route("/doi/lookup/{*doi}", get(lookup))
        .route("/validation/identifier-type", get(detect))
        .route("/validation/identifiertypes/all", get(all_types))
        .route("/validation/identifiertypes/active", get(active_types))
        .route("/validation/identifiertypes/inactive", get(inactive_types))
        .route(
            "/validation/patterns",
            get(|| async { failure(StatusCode::BAD_REQUEST, "No identifier type specified") }),
        )
        .route("/validation/patterns/{type}", get(pattern))
        .route("/affiliations/search", get(affiliations))
}

async fn lookup(State(server): State<Arc<Server>>, Path(doi): Path<String>) -> impl IntoResponse {
    let answer = match server.registry.lookup(&doi).await {
        Ok(Some(attributes)) => {
            Json(json!({ "found": true, "attributes": attributes })).into_response()
        }
        Ok(None) => Json(json!({ "found": false })).into_response(),
        Err(LookupError::InvalidDoi) => failure(StatusCode::BAD_REQUEST, "Invalid DOI format"),
        Err(LookupError::Upstream(error)) => failure(StatusCode::BAD_GATEWAY, error),
    };
    ([NO_STORE], answer)
}

async fn detect(State(server): State<Arc<Server>>, query: Query) -> impl IntoResponse {
    let doi = query.get("doi").map(String::as_str).unwrap_or_default();
    let (status, detection) = match server.registry.detect(doi).await {
        Ok(detection) => (StatusCode::OK, detection),
        Err(DetectionError::InvalidDoi) => (StatusCode::BAD_REQUEST, Detection::INVALID),
        Err(DetectionError::Unavailable) => (StatusCode::BAD_GATEWAY, Detection::UNAVAILABLE),
        Err(DetectionError::Timeout) => (StatusCode::GATEWAY_TIMEOUT, Detection::UNAVAILABLE),
    };
    (status, [NO_STORE], Json(detection))
}

async fn affiliations(State(server): State<Arc<Server>>, query: Query) -> impl IntoResponse {
    let text = query.get("q").map(String::as_str).unwrap_or_default();
    let limit = query.get("limit").map_or(20, |limit| {
        // A limit that is not a number counts as 0, as in PHP.
        limit
            .trim()
            .parse::<i64>()
            .unwrap_or_default()
            .clamp(1, 100)
    });
    Json(server.catalogues.search(text, limit as usize))
}

/// A kind of identifier for related works.
#[derive(Clone, Debug, PartialEq)]
struct Kind {
    name: String,
    pattern: String,
    description: Option<String>,
    is_active: bool,
}

impl Kind {
    fn row(&self) -> Value {
        json!({
            "name": self.name,
            "pattern": self.pattern,
            "description": self.description,
        })
    }
}

#[derive(Deserialize)]
struct ErnieKind {
    name: String,
    description: Option<String>,
    pattern: Option<String>,
    patterns: Option<Value>,
}

impl ErnieKind {
    /// ERNIE sends several patterns for each kind, the API of ELMO has room for one.
    fn pattern(&self) -> String {
        let validation = self.patterns.as_ref().and_then(|all| all.get("validation"));
        let Some(validation) = validation else {
            return plain_pattern(self.pattern.as_deref().unwrap_or_default());
        };
        let alternatives: Vec<_> = validation
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|entry| entry["pattern"].as_str())
            .map(plain_pattern)
            .filter(|pattern| !pattern.is_empty())
            .map(|pattern| format!("(?:{pattern})"))
            .collect();
        if alternatives.is_empty() {
            String::new()
        } else {
            format!("^(?:{})$", alternatives.join("|"))
        }
    }
}

/// Removes the quotes and slashes that some patterns stand in.
fn plain_pattern(pattern: &str) -> String {
    let mut pattern = pattern.trim();
    if pattern.len() > 1
        && let Some(inside) = pattern
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
    {
        pattern = inside;
    }
    let without_flags = pattern.trim_end_matches(['i', 'u']);
    if let Some(rest) = without_flags.strip_suffix('/') {
        if let Some(inside) = rest.strip_prefix('/') {
            return inside.to_owned();
        }
        if rest.ends_with('$') {
            return rest.to_owned();
        }
    }
    pattern.to_owned()
}

async fn from_ernie(server: &Server) -> Option<Vec<ErnieKind>> {
    let ernie = server.ernie.as_ref()?;
    ernie.read(List::IdentifierTypes).await
}

/// All kinds that ELMO's installation knows, changed and completed by ERNIE. What ERNIE
/// does not send is not active any more.
async fn kinds(server: &Server) -> Vec<Kind> {
    let ernie = from_ernie(server).await;
    let mut kinds: Vec<Kind> = SEEDS
        .identifier_types
        .iter()
        .map(|seed| Kind {
            name: seed.name.clone(),
            pattern: plain_pattern(&seed.pattern),
            description: seed.description.clone(),
            is_active: seed.active && ernie.is_none(),
        })
        .collect();
    for kind in ernie.iter().flatten() {
        let new = Kind {
            name: kind.name.clone(),
            pattern: kind.pattern(),
            description: kind.description.clone(),
            is_active: true,
        };
        let known = kinds
            .iter_mut()
            .find(|known| known.name.eq_ignore_ascii_case(&new.name));
        match known {
            Some(known) => *known = new,
            None => kinds.push(new),
        }
    }
    kinds
}

async fn all_types(State(server): State<Arc<Server>>) -> impl IntoResponse {
    let rows: Vec<_> = kinds(&server).await.iter().map(Kind::row).collect();
    Json(json!({ "identifierTypes": rows }))
}

async fn active_types(State(server): State<Arc<Server>>) -> impl IntoResponse {
    let rows: Vec<Value> = match (&server.ernie, from_ernie(&server).await) {
        (Some(_), Some(kinds)) => kinds
            .iter()
            .map(|kind| {
                json!({
                    "name": kind.name,
                    "pattern": kind.pattern(),
                    "description": kind.description.as_deref().unwrap_or_default(),
                })
            })
            .collect(),
        (Some(_), None) => WITHOUT_ERNIE
            .iter()
            .map(|(name, description, pattern)| {
                json!({ "name": name, "pattern": pattern, "description": description })
            })
            .collect(),
        (None, _) => sorted_rows(&server, true).await,
    };
    ([NO_STORE], Json(json!({ "identifierTypes": rows })))
}

async fn inactive_types(State(server): State<Arc<Server>>) -> impl IntoResponse {
    Json(json!({ "identifierTypes": sorted_rows(&server, false).await }))
}

async fn sorted_rows(server: &Server, active: bool) -> Vec<Value> {
    let mut kinds = kinds(server).await;
    kinds.retain(|kind| kind.is_active == active);
    kinds.sort_by_key(|kind| kind.name.to_lowercase());
    kinds.iter().map(Kind::row).collect()
}

async fn pattern(State(server): State<Arc<Server>>, Path(name): Path<String>) -> Response {
    let kinds = kinds(&server).await;
    let kind = kinds
        .iter()
        .find(|kind| kind.name.eq_ignore_ascii_case(&name));
    match kind {
        Some(kind) => Json(json!({ "pattern": kind.pattern })).into_response(),
        None => failure(
            StatusCode::NOT_FOUND,
            "No pattern found for the specified identifier type",
        ),
    }
}

/// Name, description and pattern of the kinds that are offered while ERNIE has never
/// answered.
const WITHOUT_ERNIE: [(&str, &str, &str); 6] = [
    (
        "DOI",
        "A character string used to uniquely identify an object. A DOI name is divided into two parts, a prefix and a suffix, separated by a slash.",
        r"^(?:https?:\/\/(?:dx\.)?doi\.org\/|doi:)?10\.\d{4,9}\/[\-._;()/:A-Z0-9]+$",
    ),
    (
        "URL",
        "A specific character string that constitutes a reference to a resource.",
        r"(https:\/\/www\.|http:\/\/www\.|https:\/\/|http:\/\/)?[a-zA-Z0-9]{2,}(\.[a-zA-Z0-9]{2,})(\.[a-zA-Z0-9]{2,})?",
    ),
    (
        "Handle",
        "An ID in the Handle system operated by the Corporation for National Research Initiatives (CNRI).",
        r"^(hdl:)?\d+(\.\d+)*(\/[^\s]+)?$",
    ),
    (
        "URN",
        "A unique and persistent identifier of an electronic document.",
        r"^urn:nbn:[a-zA-Z0-9.-]+:[a-zA-Z0-9.-]+:[a-zA-Z0-9.-]+$",
    ),
    (
        "RAiD",
        "A Research Activity Identifier used to identify and link research projects or activities.",
        r"^(?:https?:\/\/raid\.org\/)?10\.\d{4,9}\/raid\.[A-Za-z0-9._-]+$",
    ),
    (
        "SWHID",
        "A persistent Software Heritage identifier for source code artifacts and revisions.",
        r"^swh:1:[a-z]{3}:[0-9a-f]{40}(;origin=.*)?$",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_lose_their_wrapping() {
        for (pattern, plain) in [
            (r"^a$", r"^a$"),
            (r#" "^a$" "#, r"^a$"),
            (r"/^a\/b$/iu", r"^a\/b$"),
            (r"^a$/i", r"^a$"),
            (r"^https?:\/\/", r"^https?:\/\/"),
            (r"mini", "mini"),
            ("\"", "\""),
            ("/", "/"),
            ("", ""),
        ] {
            assert_eq!(plain_pattern(pattern), plain, "{pattern}");
        }
    }

    #[test]
    fn several_patterns_become_one() {
        let kind = |json: &str| serde_json::from_str::<ErnieKind>(json).unwrap().pattern();
        assert_eq!(
            kind(
                r#"{"name": "x", "pattern": "old", "patterns": {"validation": [{"pattern": "/^a$/i"}, {"pattern": ""}, {"pattern": "b"}]}}"#
            ),
            "^(?:(?:^a$)|(?:b))$"
        );
        assert_eq!(
            kind(r#"{"name": "x", "pattern": "old", "patterns": {"validation": []}}"#),
            ""
        );
        assert_eq!(
            kind(r#"{"name": "x", "pattern": "old", "patterns": {"detection": []}}"#),
            "old"
        );
    }
}
