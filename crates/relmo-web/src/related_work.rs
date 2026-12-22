//! Publications, datasets and samples that belong to this dataset.

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use relmo_core::dataset::RelatedWork;
use relmo_core::identifier::{Recognised, has_check_digit, recognise};
use relmo_core::validation::{Issue, Mistake, Place};
use relmo_core::vocabulary::{IdentifierType, RelationType};

use crate::cards::{Card, Cards, use_cards};
use crate::form::Form;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{IdentifierKind, Lists, entries};
use crate::ui::{BUTTON, Section, Select, TextField, message};
use crate::{api, browser};

/// Milliseconds without a key press before the type is worked out.
const PAUSE: u32 = 300;

/// Whether an identifier looks as ERNIE wants it for this type. Types that ERNIE does not
/// offer, and all of them before its list has arrived, cannot be checked.
fn has_format(identifier: &str, kind: IdentifierType, kinds: &[IdentifierKind]) -> bool {
    let identifier = identifier.trim();
    let is_known = |row: &&IdentifierKind| row.kind == kind;
    kinds.iter().find(is_known).is_none_or(|row| {
        has_check_digit(identifier, kind) && browser::fits(&row.pattern, identifier)
    })
}

fn mistakes(work: &RelatedWork, kinds: &[IdentifierKind]) -> Vec<Mistake> {
    let mut mistakes = work.mistakes();
    if let Some(kind) = work.identifier_type
        && !work.identifier.trim().is_empty()
        && !has_format(&work.identifier, kind, kinds)
    {
        mistakes.push(Mistake::RelatedIdentifier);
    }
    mistakes
}

/// Identifiers that do not fit to their type. Only the browser can check these patterns.
pub fn format_issues(form: Form, lists: Lists) -> Vec<Issue> {
    let kinds = entries(lists.identifier_types);
    let works = form.related_works.read();
    let wrong = works.iter().enumerate().filter(|(_, work)| {
        let kind = work.identifier_type;
        kind.is_some_and(|kind| {
            !work.identifier.trim().is_empty() && !has_format(&work.identifier, kind, &kinds)
        })
    });
    wrong
        .map(|(index, _)| Issue {
            place: Place::RelatedWork(index),
            mistake: Mistake::RelatedIdentifier,
        })
        .collect()
}

/// Works out the type of an identifier, if necessary with the help of its registry.
async fn detect(identifier: String, kinds: &[IdentifierKind]) -> Option<IdentifierType> {
    let fits = |row: &&IdentifierKind| browser::fits(&row.pattern, identifier.trim());
    let fitting: Vec<_> = kinds.iter().filter(fits).map(|row| row.kind).collect();
    match recognise(&identifier, &fitting) {
        Recognised::Unknown => None,
        Recognised::Known(kind) => Some(kind),
        Recognised::Registered(doi) => {
            let kind = api::registered_type(&doi).await.ok().flatten()?;
            // The registry cannot allow a type that ERNIE does not offer in this form.
            IdentifierType::parse(&kind).filter(|kind| fitting.contains(kind))
        }
    }
}

#[component]
pub fn RelatedWorks() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut works = form.related_works;
    let cards = use_cards(works, "related", "relatedWork", "related-add", |work| {
        work.identifier.trim().to_owned()
    });
    let count = works.read().len();
    let entry = if count == 1 {
        "relatedWork.entrySingular"
    } else {
        "relatedWork.entryPlural"
    };
    rsx! {
        Section {
            id: "related",
            title: i18n.t("relatedWork.title"),
            help: "help-relatedwork-fg",
            meta: rsx! {
                span { class: "badge", {format!("{count} {}", i18n.t(entry))} }
            },
            if count == 0 {
                p { class: "empty", {i18n.t("relmo.empty.relatedWork")} }
            } else {
                ol { class: "flex flex-col gap-3", role: "list",
                    for (index , work) in works.read().iter().cloned().enumerate() {
                        WorkCard {
                            key: "{work.id}",
                            cards,
                            id: work.id,
                            index,
                            count,
                            work: work.value,
                        }
                    }
                }
            }
            button {
                id: "related-add",
                r#type: "button",
                class: "{BUTTON} mt-4",
                onclick: move |_| {
                    let id = works.write().push(RelatedWork::default());
                    cards.begin(id, "relation");
                },
                Glyph { icon: Icon::Plus }
                {i18n.t("relatedWork.addEntry")}
            }
        }
    }
}

#[component]
fn WorkCard(cards: Cards, id: u32, index: usize, count: usize, work: RelatedWork) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let mut works = form.related_works;
    // The identifier that still needs a type. Choosing one by hand ends the search.
    let mut searched = use_signal(|| None::<String>);
    let mut is_uncertain = use_signal(|| false);
    use_resource(move || {
        let identifier = searched();
        let kinds = entries(lists.identifier_types);
        async move {
            let Some(identifier) = identifier else { return };
            TimeoutFuture::new(PAUSE).await;
            let kind = detect(identifier, &kinds).await;
            if let Some(work) = works.write().get_mut(id) {
                work.identifier_type = kind;
            }
            is_uncertain.set(kind.is_none());
            searched.set(None);
        }
    });

    let mut relations = entries(lists.relations).to_vec();
    relations.sort_by_key(|relation| relation.kind.label());
    let hint = (relations.iter())
        .find(|relation| Some(relation.kind) == work.relation)
        .map(|relation| relation.description.clone())
        .filter(|description| !description.is_empty());
    let relations = with_current(
        relations.iter().map(|row| row.kind).collect(),
        work.relation,
    );
    let relations = relations
        .into_iter()
        .map(|it| (it.as_str().to_owned(), it.label()));
    let kinds = entries(lists.identifier_types);
    let types = with_current(
        kinds.iter().map(|row| row.kind).collect(),
        work.identifier_type,
    );
    let types = types
        .into_iter()
        .map(|it| (it.as_str().to_owned(), it.as_str().to_owned()));

    let is_empty = work == RelatedWork::default();
    let mistakes = mistakes(&work, &kinds);
    let error = |of_field: &[Mistake]| message(i18n, &mistakes, of_field);
    let is_searching = searched.read().is_some();
    let status = if is_searching {
        Some(i18n.t("relatedWork.identifierChecking"))
    } else {
        is_uncertain().then(|| i18n.t("relatedWork.identifierUncertain"))
    };
    let name = match work.identifier.trim() {
        "" => i18n.t("relatedWork.incompleteEntry"),
        identifier => identifier.to_owned(),
    };
    let summary = rsx! {
        div { class: "min-w-0 flex-1 flex flex-wrap items-center gap-x-2 gap-y-1",
            span { class: "font-semibold break-words min-w-0", "{name}" }
            if let Some(relation) = work.relation {
                span { class: "badge", {relation.label()} }
            }
            if let Some(kind) = work.identifier_type {
                span { class: "badge", {kind.as_str()} }
            }
            if !is_empty && !mistakes.is_empty() && !is_searching {
                span { class: "badge badge-warning",
                    Glyph { icon: Icon::Warning, class: "size-4" }
                    {i18n.t("relmo.entry.incomplete")}
                }
            }
        }
    };
    rsx! {
        Card { cards, id, index, count, name: name.clone(), summary,
            Select {
                id: "related-{id}-relation",
                class: "sm:col-span-2",
                label: i18n.t("relatedWork.relation"),
                help: "help-relatedwork-relation",
                value: work.relation.map_or("", RelationType::as_str),
                options: relations.collect::<Vec<_>>(),
                placeholder: i18n.t("general.choose"),
                required: true,
                hint,
                error: error(&[Mistake::Relation]),
                onchange: move |relation: String| {
                    if let Some(work) = works.write().get_mut(id) {
                        work.relation = RelationType::parse(&relation);
                    }
                },
            }
            TextField {
                id: "related-{id}-identifier",
                label: i18n.t("relatedWork.identifier"),
                help: "help-relatedwork-identifier",
                value: work.identifier.clone(),
                required: true,
                error: error(&[Mistake::RelatedIdentifier]),
                oninput: move |identifier: String| {
                    if let Some(work) = works.write().get_mut(id) {
                        work.identifier.clone_from(&identifier);
                        work.identifier_type = None;
                    }
                    is_uncertain.set(false);
                    searched.set(Some(identifier).filter(|it| !it.trim().is_empty()));
                },
            }
            div {
                Select {
                    id: "related-{id}-type",
                    label: i18n.t("relatedWork.identifierType"),
                    help: "help-relatedwork-identifiertype",
                    value: work.identifier_type.map_or("", IdentifierType::as_str),
                    options: types.collect::<Vec<_>>(),
                    placeholder: i18n.t("general.choose"),
                    required: true,
                    error: error(&[Mistake::RelatedIdentifierType]).filter(|_| !is_searching),
                    onchange: move |kind: String| {
                        searched.set(None);
                        is_uncertain.set(false);
                        if let Some(work) = works.write().get_mut(id) {
                            work.identifier_type = IdentifierType::parse(&kind);
                        }
                    },
                }
                p { class: "field-hint", role: "status", {status.unwrap_or_default()} }
            }
        }
    }
}

/// A file may contain a value that ERNIE does not offer.
fn with_current<T: Copy + PartialEq>(mut offered: Vec<T>, current: Option<T>) -> Vec<T> {
    if let Some(current) = current
        && !offered.contains(&current)
    {
        offered.push(current);
    }
    offered
}
