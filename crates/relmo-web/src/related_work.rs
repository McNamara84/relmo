//! Publications, datasets and samples that belong to this dataset.

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use relmo_core::dataset::RelatedWork;
use relmo_core::gravity::SourceType;
use relmo_core::identifier::{Recognised, bare, has_check_digit, recognise};
use relmo_core::validation::{Issue, Mistake, Place};
use relmo_core::vocabulary::{IdentifierType, RelationType};

use crate::cards::{Card, Cards, use_cards};
use crate::form::Form;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{IdentifierKind, Lists, entries};
use crate::ui::{BUTTON, Choice, Section, Select, TextField, message};
use crate::{api, browser};

/// Milliseconds without a key press before the type is worked out.
const PAUSE: u32 = 300;

/// Whether an identifier looks as ERNIE wants it for this type. Types that ERNIE does not
/// offer, and all of them before its list has arrived, cannot be checked.
pub fn has_format(identifier: &str, kind: IdentifierType, kinds: &[IdentifierKind]) -> bool {
    let identifier = bare(identifier, kind);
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
    let is_wrong = |identifier: &str, kind: Option<IdentifierType>| {
        kind.is_some_and(|kind| {
            !identifier.trim().is_empty() && !has_format(identifier, kind, &kinds)
        })
    };
    let sources = form.sources.read();
    let sources = sources.iter().enumerate().filter(|(_, source)| {
        source.kind == SourceType::Model && is_wrong(&source.identifier, source.identifier_type)
    });
    let works = form.related_works.read();
    let works = works
        .iter()
        .enumerate()
        .filter(|(_, work)| is_wrong(&work.identifier, work.identifier_type));
    let sources = sources.map(|(index, _)| Issue {
        place: Place::DataSource(index),
        mistake: Mistake::SourceIdentifier,
    });
    let works = works.map(|(index, _)| Issue {
        place: Place::RelatedWork(index),
        mistake: Mistake::RelatedIdentifier,
    });
    sources.chain(works).collect()
}

/// Works out the type of an identifier, if necessary with the help of its registry.
async fn detect(identifier: String, kinds: &[IdentifierKind]) -> Option<IdentifierType> {
    let fits = |row: &&IdentifierKind| browser::fits(&row.pattern, bare(&identifier, row.kind));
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

/// The search for the type of an identifier that somebody is typing.
#[derive(Clone, Copy, PartialEq)]
pub struct Detection {
    /// The identifier that still needs a type.
    searched: Signal<Option<String>>,
    is_uncertain: Signal<bool>,
}

/// `set` gets the type a moment after the last key press.
pub fn use_detection(mut set: impl FnMut(Option<IdentifierType>) + Copy + 'static) -> Detection {
    let lists = use_context::<Lists>();
    let mut searched = use_signal(|| None::<String>);
    let mut is_uncertain = use_signal(|| false);
    use_resource(move || {
        let identifier = searched();
        let kinds = entries(lists.identifier_types);
        async move {
            let Some(identifier) = identifier else { return };
            TimeoutFuture::new(PAUSE).await;
            let kind = detect(identifier, &kinds).await;
            set(kind);
            is_uncertain.set(kind.is_none());
            searched.set(None);
        }
    });
    Detection {
        searched,
        is_uncertain,
    }
}

impl Detection {
    pub fn start(mut self, identifier: &str) {
        self.is_uncertain.set(false);
        let is_there = !identifier.trim().is_empty();
        self.searched.set(is_there.then(|| identifier.to_owned()));
    }

    /// Somebody has chosen the type by hand.
    pub fn stop(mut self) {
        self.searched.set(None);
        self.is_uncertain.set(false);
    }

    pub fn is_running(self) -> bool {
        self.searched.read().is_some()
    }

    /// What to say below the type.
    pub fn status(self, i18n: I18n) -> String {
        if self.is_running() {
            i18n.t("relatedWork.identifierChecking")
        } else if (self.is_uncertain)() {
            i18n.t("relatedWork.identifierUncertain")
        } else {
            String::new()
        }
    }
}

/// All types that ERNIE offers and the one that is chosen.
pub fn type_choices(kinds: &[IdentifierKind], current: Option<IdentifierType>) -> Vec<Choice> {
    let kinds = with_current(kinds.iter().map(|row| row.kind).collect(), current);
    let choice = |kind: &IdentifierType| (kind.as_str().to_owned(), kind.as_str().to_owned());
    kinds.iter().map(choice).collect()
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
    let entries = i18n.count(
        count,
        "relatedWork.entrySingular",
        "relatedWork.entryPlural",
    );
    rsx! {
        Section {
            id: "related",
            title: i18n.t("relatedWork.title"),
            help: "help-relatedwork-fg",
            meta: rsx! {
                span { class: "badge", "{entries}" }
            },
            if count == 0 {
                p { class: "empty", {i18n.t("relmo.empty.relatedWork")} }
            } else {
                ol { class: "flex flex-col gap-2", role: "list",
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
                class: "{BUTTON} mt-2.5",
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
    let detection = use_detection(move |kind| {
        if let Some(work) = works.write().get_mut(id) {
            work.identifier_type = kind;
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

    let is_empty = work == RelatedWork::default();
    let mistakes = mistakes(&work, &kinds);
    let error = |of_field: &[Mistake]| message(i18n, &mistakes, of_field);
    let is_searching = detection.is_running();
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
                class: "lg:col-span-4",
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
                class: "md:col-span-5",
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
                    detection.start(&identifier);
                },
            }
            Select {
                id: "related-{id}-type",
                class: "md:col-span-3",
                label: i18n.t("relatedWork.identifierType"),
                help: "help-relatedwork-identifiertype",
                value: work.identifier_type.map_or("", IdentifierType::as_str),
                options: type_choices(&kinds, work.identifier_type),
                placeholder: i18n.t("general.choose"),
                required: true,
                error: error(&[Mistake::RelatedIdentifierType]).filter(|_| !is_searching),
                notes: rsx! {
                    p { class: "field-hint", role: "status", {detection.status(i18n)} }
                },
                onchange: move |kind: String| {
                    detection.stop();
                    if let Some(work) = works.write().get_mut(id) {
                        work.identifier_type = IdentifierType::parse(&kind);
                    }
                },
            }
        }
    }
}

/// A file may contain a value that ERNIE does not offer.
pub fn with_current<T: Copy + PartialEq>(mut offered: Vec<T>, current: Option<T>) -> Vec<T> {
    if let Some(current) = current
        && !offered.contains(&current)
    {
        offered.push(current);
    }
    offered
}
