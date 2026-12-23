//! Lists for the fields of the form.
//!
//! Each list comes from ERNIE. While ERNIE has never answered, a short list with the
//! most important entries has to do. Without ERNIE it is the list of ELMO's installation.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use relmo_core::vocabulary::RelationType;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{NO_STORE, Query, failure, raw_json};
use crate::ernie::List;
use crate::seeds::{self, SEEDS, Seed};
use crate::server::Server;

pub fn routes() -> Router<Arc<Server>> {
    Router::new()
        .route("/vocabs/resourcetypes", get(resource_types))
        .route("/vocabs/titletypes", get(title_types))
        .route("/vocabs/descriptiontypes", get(description_types))
        .route("/vocabs/languages", get(languages))
        .route("/vocabs/relations", get(relations))
        .route("/vocabs/roles", get(roles))
        .route("/vocabs/roles/{type}", get(roles_of_type))
        .route("/vocabs/msl-laboratories", get(laboratories))
        .route("/vocabs/pid4inst/instruments", get(instruments))
        .route("/vocabs/icgemformats", get(|| gem(&SEEDS.icgem_formats)))
        .route("/vocabs/modeltypes", get(|| gem(&SEEDS.model_types)))
        .route(
            "/vocabs/mathreps",
            get(|| gem(&SEEDS.mathematical_representations)),
        )
        .route("/vocabs/freekeywords/all", get(all_keywords))
        .route("/vocabs/freekeywords/curated", get(curated_keywords))
        .route("/vocabs/freekeywords/uncurated", get(uncurated_keywords))
}

/// An entry of a list from ERNIE.
#[derive(Clone, Debug, Deserialize)]
pub struct Entry {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    /// Only languages have a code.
    #[serde(default)]
    code: String,
}

impl Entry {
    fn new(id: i64, name: &str, description: &str) -> Self {
        Self {
            id,
            name: name.to_owned(),
            description: Some(description.to_owned()),
            code: String::new(),
        }
    }
}

/// The entries of ERNIE, or `without` as long as ERNIE never answered.
/// `None` if this server does not use ERNIE.
async fn entries(server: &Server, list: List, without: Vec<Entry>) -> Option<Vec<Entry>> {
    let ernie = server.ernie.as_ref()?;
    Some(ernie.read(list).await.unwrap_or(without))
}

pub async fn known_resource_types(server: &Server) -> Option<Vec<Entry>> {
    let without = vec![
        Entry::new(
            2,
            "Award",
            "A grant, prize, or other financial or honorary acknowledgment",
        ),
        Entry::new(10, "Dataset", "Data encoded in a defined structure"),
        Entry::new(
            22,
            "Poster",
            "A visual presentation of information, data, or findings",
        ),
        Entry::new(
            24,
            "Presentation",
            "Slides or other presentation material shared as a research output",
        ),
        Entry::new(
            21,
            "Other",
            "Other resource type not covered by the available options",
        ),
        Entry::new(
            23,
            "Project",
            "An organized research activity with defined goals and resources",
        ),
    ];
    entries(server, List::ResourceTypes, without).await
}

async fn resource_types(State(server): State<Arc<Server>>) -> impl IntoResponse {
    let row = |id: i64, name: &str, description: Option<&str>| json!({ "id": id, "resource_type_general": name, "description": description });
    let seeds = &SEEDS.resource_types;
    let rows: Vec<Value> = match known_resource_types(&server).await {
        Some(entries) => entries
            .iter()
            .map(|entry| {
                let id = seeds::number(seeds, &entry.name, entry.id);
                // The help shows the descriptions, and ERNIE does not need to have them.
                let description = (entry.description.as_deref())
                    .filter(|description| !description.trim().is_empty())
                    .or_else(|| seeds::description(seeds, &entry.name));
                row(id, &entry.name, Some(description.unwrap_or_default()))
            })
            .collect(),
        None => seeds::sorted(seeds)
            .iter()
            .map(|seed| row(seed.id, &seed.name, seed.description.as_deref()))
            .collect(),
    };
    ([NO_STORE], Json(rows))
}

async fn title_types(State(server): State<Arc<Server>>) -> impl IntoResponse {
    let without = vec![
        Entry::new(1, "Main Title", ""),
        Entry::new(2, "Alternative Title", ""),
        Entry::new(4, "Translated Title", ""),
    ];
    let row = |id: i64, name: &str| json!({ "id": id, "name": name });
    let seeds = &SEEDS.title_types;
    let rows: Vec<Value> = match entries(&server, List::TitleTypes, without).await {
        Some(entries) => entries
            .iter()
            .map(|entry| row(seeds::number(seeds, &entry.name, entry.id), &entry.name))
            .collect(),
        None => seeds::sorted(seeds)
            .iter()
            .map(|seed| row(seed.id, &seed.name))
            .collect(),
    };
    ([NO_STORE], Json(rows))
}

/// ELMO passes these on as they are, so all fields of ERNIE stay.
async fn description_types(State(server): State<Arc<Server>>) -> impl IntoResponse {
    let types = match &server.ernie {
        Some(ernie) => ernie.read::<Value>(List::DescriptionTypes).await,
        None => None,
    };
    let types = types.map(|mut types| match types.get_mut("value") {
        Some(value) => value.take(),
        None => types,
    });
    let types = types.unwrap_or_else(|| {
        json!([
            { "id": 1, "name": "Abstract", "slug": "Abstract" },
            { "id": 2, "name": "Methods", "slug": "Methods" },
            { "id": 5, "name": "Technical Info", "slug": "TechnicalInfo" },
            { "id": 6, "name": "Other", "slug": "Other" },
        ])
    });
    ([NO_STORE], Json(types))
}

async fn languages(State(server): State<Arc<Server>>) -> impl IntoResponse {
    let language = |id, name, code: &str| Entry {
        code: code.to_owned(),
        ..Entry::new(id, name, "")
    };
    let without = vec![language(1, "English", "en"), language(2, "German", "de")];
    let row = |id: i64, name: &str, code: &str| json!({ "id": id, "name": name, "code": code });
    let rows: Vec<Value> = match entries(&server, List::Languages, without).await {
        Some(entries) => entries
            .iter()
            .map(|entry| {
                let seed = SEEDS.languages.iter().find(|seed| seed.code == entry.code);
                let name = seed.map_or(&entry.name, |seed| &seed.name);
                let id = seeds::number(&SEEDS.languages, name, entry.id);
                row(id, &entry.name, &entry.code)
            })
            .collect(),
        None => seeds::sorted(&SEEDS.languages)
            .iter()
            .map(|seed| row(seed.id, &seed.name, &seed.code))
            .collect(),
    };
    ([NO_STORE], Json(rows))
}

async fn relations(State(server): State<Arc<Server>>) -> impl IntoResponse {
    let without = vec![
        Entry::new(1, "IsCitedBy", "indicates that B includes A in a citation"),
        Entry::new(2, "Cites", "indicates that A includes B in a citation"),
        Entry::new(3, "IsSupplementTo", "indicates that A is a supplement to B"),
        Entry::new(
            4,
            "IsSupplementedBy",
            "indicates that B is a supplement to A",
        ),
        Entry::new(
            39,
            "Other",
            "indicates another relationship type that requires additional context",
        ),
    ];
    let seeds = &SEEDS.relations;
    let row = |id: i64, relation: RelationType, description: Option<&str>| {
        json!({
            "id": id,
            "name": relation.as_str(),
            "label": relation.label(),
            "description": description,
        })
    };
    let from_ernie = entries(&server, List::RelationTypes, without).await;
    let from_ernie: Vec<Value> = from_ernie
        .iter()
        .flatten()
        .filter_map(|entry| {
            let Some(relation) = RelationType::parse(&entry.name) else {
                tracing::warn!(
                    "ERNIE: DataCite does not know the relation \"{}\"",
                    entry.name
                );
                return None;
            };
            let id = seeds::number(seeds, relation.as_str(), entry.id);
            let description = entry.description.as_deref().unwrap_or_default();
            Some(row(id, relation, Some(description)))
        })
        .collect();
    let relations = if from_ernie.is_empty() {
        seeds::sorted(seeds)
            .iter()
            .filter_map(|seed| {
                let relation = RelationType::parse(&seed.name)?;
                Some(row(seed.id, relation, seed.description.as_deref()))
            })
            .collect()
    } else {
        from_ernie
    };
    ([NO_STORE], Json(json!({ "relations": relations })))
}

async fn roles(state: State<Arc<Server>>, query: Query) -> Response {
    let wanted = query.get("type").cloned();
    roles_of_type(state, Path(wanted.unwrap_or_else(|| "all".to_owned()))).await
}

async fn roles_of_type(State(server): State<Arc<Server>>, Path(wanted): Path<String>) -> Response {
    #[derive(Clone, Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Role {
        name: String,
        for_institutions: i64,
    }

    if !["all", "person", "institution", "both"].contains(&wanted.as_str()) {
        let answer = failure(StatusCode::BAD_REQUEST, "Invalid roles type specified");
        return ([NO_STORE], answer).into_response();
    }
    let role = |entry: &Entry, for_institutions| Role {
        name: entry.name.clone(),
        for_institutions,
    };
    let named = |names: &[&str]| {
        let names = names.iter().zip(1..);
        names.map(|(name, id)| Entry::new(id, name, "")).collect()
    };
    let persons = || entries(&server, List::PersonRoles, named(&PERSON_ROLES));
    let institutions = || entries(&server, List::InstitutionRoles, named(&INSTITUTION_ROLES));

    let mut found: Vec<Role> = Vec::new();
    if wanted == "both" {
        let institutions = institutions().await.unwrap_or_default();
        let is_both = |entry: &&Entry| {
            institutions
                .iter()
                .any(|institution| institution.name == entry.name)
        };
        let persons = persons().await.unwrap_or_default();
        found.extend(persons.iter().filter(is_both).map(|entry| role(entry, 2)));
    }
    if wanted == "all" || wanted == "person" {
        let persons = persons().await.unwrap_or_default();
        found.extend(persons.iter().map(|entry| role(entry, 0)));
    }
    if wanted == "all" || wanted == "institution" {
        let institutions = institutions().await.unwrap_or_default();
        found.extend(institutions.iter().map(|entry| role(entry, 1)));
    }
    // A role in both lists stands at its first place, with the value of the second.
    let mut roles: Vec<Role> = Vec::new();
    for role in found {
        match roles.iter_mut().find(|known| known.name == role.name) {
            Some(known) => *known = role,
            None => roles.push(role),
        }
    }
    if !roles.is_empty() {
        return ([NO_STORE], Json(roles)).into_response();
    }

    let group = match wanted.as_str() {
        "person" => Some(0),
        "institution" => Some(1),
        "both" => Some(2),
        _ => None,
    };
    let rows: Vec<Value> = SEEDS
        .roles
        .iter()
        .filter(|seed| group.is_none_or(|group| seed.for_institutions == group))
        .map(|seed| {
            json!({
                "role_id": seed.id,
                "ernie_id": null,
                "name": seed.name,
                "description": seed.description,
                "forInstitutions": seed.for_institutions,
            })
        })
        .collect();
    ([NO_STORE], Json(rows)).into_response()
}

const PERSON_ROLES: [&str; 16] = [
    "Data Collector",
    "Data Curator",
    "Data Manager",
    "Editor",
    "Producer",
    "Project Leader",
    "Project Manager",
    "Project Member",
    "Related Person",
    "Researcher",
    "Rights Holder",
    "Sponsor",
    "Supervisor",
    "Translator",
    "Work Package Leader",
    "Other",
];

const INSTITUTION_ROLES: [&str; 13] = [
    "Data Collector",
    "Data Manager",
    "Distributor",
    "Hosting Institution",
    "Producer",
    "Registration Agency",
    "Registration Authority",
    "Research Group",
    "Rights Holder",
    "Sponsor",
    "Translator",
    "Work Package Leader",
    "Other",
];

/// The part of a list from ERNIE that says how many entries follow.
#[derive(Deserialize)]
struct Page<Item> {
    data: Vec<Item>,
}

async fn laboratories(State(server): State<Arc<Server>>) -> Response {
    if let Some(ernie) = &server.ernie
        && let Some(snapshot) = ernie.get(List::MslLaboratories).await
        && serde_json::from_str::<Page<Value>>(snapshot.json())
            .is_ok_and(|page| !page.data.is_empty())
    {
        return raw_json(snapshot.json().to_owned());
    }
    failure(
        StatusCode::SERVICE_UNAVAILABLE,
        "MSL laboratories are currently unavailable",
    )
}

/// Only what the form shows. ERNIE sends much more about each instrument.
async fn instruments(State(server): State<Arc<Server>>) -> Response {
    #[derive(Deserialize, Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Instrument {
        pid: Option<String>,
        pid_type: Option<String>,
        name: Option<String>,
        instrument_types: Option<Vec<Value>>,
    }

    let page = match &server.ernie {
        Some(ernie) => ernie.read::<Page<Instrument>>(List::Instruments).await,
        None => None,
    };
    let mut instruments = page.map(|page| page.data).unwrap_or_default();
    if instruments.is_empty() {
        let answer = json!({
            "error": "PID4INST instruments currently unavailable",
            "instruments": [],
        });
        return (StatusCode::SERVICE_UNAVAILABLE, Json(answer)).into_response();
    }
    for instrument in &mut instruments {
        instrument.pid.get_or_insert_default();
        instrument
            .pid_type
            .get_or_insert_with(|| "Handle".to_owned());
        instrument.name.get_or_insert_default();
        instrument.instrument_types.get_or_insert_default();
    }
    Json(instruments).into_response()
}

/// Lists for global gravity field models. They are part of ELMO itself.
async fn gem(seeds: &'static [Seed]) -> Json<&'static [Seed]> {
    Json(seeds)
}

async fn all_keywords(State(server): State<Arc<Server>>) -> Response {
    let keywords = keywords(&server, |_| true);
    if keywords.is_empty() {
        return failure(StatusCode::NOT_FOUND, "No keywords found");
    }
    Json(keywords).into_response()
}

async fn curated_keywords(State(server): State<Arc<Server>>) -> impl IntoResponse {
    Json(keywords(&server, |is_curated| is_curated))
}

async fn uncurated_keywords(State(server): State<Arc<Server>>) -> Response {
    let keywords = keywords(&server, |is_curated| !is_curated);
    if keywords.is_empty() {
        return failure(StatusCode::NOT_FOUND, "No uncurated keywords found");
    }
    Json(keywords).into_response()
}

fn keywords(server: &Server, is_wanted: impl Fn(bool) -> bool) -> Vec<Value> {
    let keywords = server.keywords.all().into_iter();
    keywords
        .filter(|keyword| is_wanted(keyword.curated))
        .map(|keyword| json!({ "free_keyword": keyword.keyword }))
        .collect()
}
