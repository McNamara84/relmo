//! The lists that the form offers for choosing.

use std::collections::HashMap;
use std::rc::Rc;

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use relmo_core::dataset::Laboratory;
use relmo_core::vocabulary::{DescriptionType, IdentifierType, RelationType, Role, TitleType};
use relmo_core::vocabulary::{KeywordThesaurus, ResourceType};
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::api::{self, Failure};
use crate::browser;

/// Seconds to wait before asking again for a list that did not arrive.
const RETRIES: [u32; 4] = [2, 5, 15, 60];

/// A list, or `None` until it has arrived.
type List<T> = Resource<Rc<Vec<T>>>;

#[derive(Clone, Copy, PartialEq)]
pub struct Lists {
    pub resource_types: List<ResourceTypeRow>,
    pub title_types: List<TitleType>,
    pub languages: List<Language>,
    pub description_types: List<DescriptionType>,
    pub person_roles: List<Role>,
    pub institution_roles: List<Role>,
    pub relations: List<Relation>,
    pub identifier_types: List<IdentifierKind>,
    pub instruments: List<InstrumentRow>,
    pub thesauri: List<ThesaurusRow>,
    pub curated_keywords: List<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResourceTypeRow {
    pub kind: ResourceType,
    /// The number in the address of its licenses.
    pub id: i64,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Language {
    pub name: String,
    pub code: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Relation {
    pub kind: RelationType,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IdentifierKind {
    pub kind: IdentifierType,
    pub pattern: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InstrumentRow {
    pub pid: String,
    pub pid_type: IdentifierType,
    pub name: String,
    pub types: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThesaurusRow {
    pub thesaurus: KeywordThesaurus,
    pub name: String,
    /// The end of the address of its file.
    pub file: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LaboratoryRow {
    pub laboratory: Laboratory,
    /// The field of research. Empty if ERNIE does not say.
    pub domain: String,
    pub country: String,
}

/// A row that consists of a name and maybe a description.
#[derive(Deserialize)]
struct Named {
    name: String,
    #[serde(default)]
    description: Option<String>,
}

impl Lists {
    /// Sets up the context and loads all lists at the same time.
    pub fn provide() -> Self {
        let lists = Self {
            resource_types: use_resource(|| async {
                #[derive(Deserialize)]
                struct Row {
                    id: i64,
                    resource_type_general: String,
                    description: Option<String>,
                }
                let rows: Vec<Row> = load("api/v2/vocabs/resourcetypes").await;
                collect(rows, |row| {
                    Some(ResourceTypeRow {
                        kind: ResourceType::parse(&row.resource_type_general)?,
                        id: row.id,
                        description: row.description.unwrap_or_default(),
                    })
                })
            }),
            title_types: use_resource(|| async {
                let rows: Vec<Named> = load("api/v2/vocabs/titletypes").await;
                collect(rows, |row| TitleType::parse(&row.name))
            }),
            languages: use_resource(|| async {
                Rc::new(load::<Vec<Language>>("api/v2/vocabs/languages").await)
            }),
            description_types: use_resource(|| async {
                #[derive(Deserialize)]
                struct Row {
                    slug: String,
                }
                let rows: Vec<Row> = load("api/v2/vocabs/descriptiontypes").await;
                collect(rows, |row| DescriptionType::parse(&row.slug))
            }),
            person_roles: use_resource(|| roles("person")),
            institution_roles: use_resource(|| roles("institution")),
            relations: use_resource(|| async {
                #[derive(Deserialize)]
                struct Relations {
                    relations: Vec<Named>,
                }
                let answer: Relations = load("api/v2/vocabs/relations").await;
                collect(answer.relations, |row| {
                    Some(Relation {
                        kind: RelationType::parse(&row.name)?,
                        description: row.description.unwrap_or_default(),
                    })
                })
            }),
            identifier_types: use_resource(|| async {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Kinds {
                    identifier_types: Vec<Row>,
                }
                #[derive(Deserialize)]
                struct Row {
                    name: String,
                    pattern: String,
                    description: Option<String>,
                }
                let answer: Kinds = load("api/v2/validation/identifiertypes/active").await;
                collect(answer.identifier_types, |row| {
                    Some(IdentifierKind {
                        kind: IdentifierType::parse(&row.name)?,
                        pattern: row.pattern,
                        description: row.description.unwrap_or_default(),
                    })
                })
            }),
            instruments: use_resource(|| async {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Row {
                    pid: String,
                    pid_type: String,
                    name: String,
                    #[serde(default)]
                    instrument_types: Vec<String>,
                }
                let rows: Vec<Row> = optional("api/v2/vocabs/pid4inst/instruments").await;
                collect(rows, |row| {
                    let is_complete = !row.pid.is_empty() && !row.name.is_empty();
                    is_complete.then(|| InstrumentRow {
                        pid_type: IdentifierType::parse(&row.pid_type)
                            .unwrap_or(IdentifierType::Handle),
                        pid: row.pid,
                        name: row.name,
                        types: row.instrument_types,
                    })
                })
            }),
            thesauri: use_resource(|| async {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct State {
                    available: bool,
                    display_name: String,
                }
                let mut states: HashMap<String, State> =
                    load("api/v2/vocabs/thesauri/availability").await;
                let mut row = |(thesaurus, key, file)| {
                    let state = states.remove(key).filter(|state| state.available)?;
                    Some(ThesaurusRow {
                        thesaurus,
                        name: state.display_name,
                        file,
                    })
                };
                Rc::new(THESAURI.into_iter().filter_map(&mut row).collect())
            }),
            curated_keywords: use_resource(|| async {
                #[derive(Deserialize)]
                struct Row {
                    free_keyword: String,
                }
                let rows: Vec<Row> = optional("api/v2/vocabs/freekeywords/curated").await;
                collect(rows, |row| Some(row.free_keyword))
            }),
        };
        use_context_provider(|| lists)
    }
}

/// The thesauri of the form in its order, with their key in the list of what ERNIE offers
/// and with the name of their file. ERNIE does not have those of the multi-scale
/// laboratories, which also have a section of their own.
const THESAURI: [(KeywordThesaurus, &str, &str); 5] = [
    (
        KeywordThesaurus::Science,
        "science_keywords",
        "gcmd-science-keywords",
    ),
    (KeywordThesaurus::Platforms, "platforms", "gcmd-platforms"),
    (
        KeywordThesaurus::Instruments,
        "instruments",
        "gcmd-instruments",
    ),
    (
        KeywordThesaurus::Chronostratigraphy,
        "chronostratigraphy",
        "chronostrat-timescale",
    ),
    (KeywordThesaurus::Gemet, "gemet", "gemet"),
];

/// The laboratories by domain and name. Only loaded where the form has them.
pub async fn laboratories() -> Rc<Vec<LaboratoryRow>> {
    #[derive(Deserialize)]
    struct Answer {
        data: Vec<Row>,
    }
    #[derive(Deserialize)]
    struct Row {
        identifier: String,
        name: Option<String>,
        /// The name with the affiliation.
        display_name: Option<String>,
        affiliation_name: Option<String>,
        affiliation_ror: Option<String>,
        scientific_domain: Option<String>,
        country: Option<String>,
    }
    let answer: Answer = load("api/v2/vocabs/msl-laboratories").await;
    let rows = answer.data.into_iter().filter_map(|row| {
        let mut names = [row.name, row.display_name].into_iter().flatten();
        Some(LaboratoryRow {
            laboratory: Laboratory {
                id: row.identifier,
                name: names.find(|name| !name.is_empty())?,
                affiliation: row.affiliation_name.unwrap_or_default(),
                ror: row.affiliation_ror.unwrap_or_default(),
            },
            domain: row.scientific_domain.unwrap_or_default(),
            country: row.country.unwrap_or_default(),
        })
    });
    let mut rows: Vec<_> = rows.collect();
    // Those without a domain come last.
    rows.sort_by_cached_key(|row| {
        let LaboratoryRow {
            laboratory, domain, ..
        } = row;
        let names = [domain, &laboratory.name].map(|name| browser::folded(name));
        (domain.is_empty(), names)
    });
    Rc::new(rows)
}

fn collect<Row, T>(rows: Vec<Row>, read: impl FnMut(Row) -> Option<T>) -> Rc<Vec<T>> {
    Rc::new(rows.into_iter().filter_map(read).collect())
}

async fn roles(of: &str) -> Rc<Vec<Role>> {
    let rows: Vec<Named> = load(&format!("api/v2/vocabs/roles?type={of}")).await;
    collect(rows, |row| Role::parse(&row.name))
}

/// Asks until there is an answer, because nobody can fill in the form without it.
async fn load<T: DeserializeOwned>(address: &str) -> T {
    let mut pauses = RETRIES.iter().chain(std::iter::repeat(&60));
    loop {
        match api::fetch(address).await {
            Ok(list) => return list,
            Err(error) => {
                web_sys::console::warn_1(&format!("{address}: {error}").into());
                let seconds = pauses.next().copied().unwrap_or(60);
                TimeoutFuture::new(seconds * 1000).await;
            }
        }
    }
}

/// A list that may not exist on this server.
async fn optional<T: DeserializeOwned + Default>(address: &str) -> T {
    match api::fetch(address).await {
        Err(Failure::Status(_)) => T::default(),
        Err(Failure::Network(_)) => load(address).await,
        Ok(list) => list,
    }
}

/// What a list contains so far.
pub fn entries<T>(list: List<T>) -> Rc<Vec<T>> {
    list.read().as_ref().map(Rc::clone).unwrap_or_default()
}
