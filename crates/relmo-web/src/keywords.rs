//! Keywords from thesauri, one field for each thesaurus.
//!
//! The vocabularies of the multi-scale laboratories have a section of their own. The
//! sources of a gravity field model use the same field to name satellites.

use std::collections::HashSet;
use std::rc::Rc;

use dioxus::prelude::*;
use relmo_core::dataset::Keyword;
use relmo_core::search::Found;
use relmo_core::thesaurus::{SEPARATOR, Thesaurus};
use relmo_core::vocabulary::KeywordThesaurus;

use crate::api;
use crate::combobox::{Combobox, PendingSearch, Suggestion, Tag, Tags, too_short, use_search_text};
use crate::form::Form;
use crate::help::HelpButton;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{Lists, entries};
use crate::thesaurus::{Shared, TreeDialog};
use crate::ui::{Assistant, BUTTON, ErrorText, Section, described_by, use_visit};

/// Shorter texts fit to too much.
const SHORTEST_SEARCH: usize = 3;
const MOST_SUGGESTIONS: usize = 50;

/// A thesaurus on its way: nobody needed it yet, it is loading, or this is the result.
pub type Loaded = Option<Result<Shared, String>>;

/// Where the chosen concepts of a thesaurus are kept.
#[derive(Clone, Copy, PartialEq)]
pub enum Basket {
    /// With the keywords of the dataset, next to those of the other thesauri.
    Keywords(KeywordThesaurus),
    /// In the data source with this id.
    Satellites(u32),
}

impl Basket {
    pub fn thesaurus(self) -> KeywordThesaurus {
        match self {
            Self::Keywords(thesaurus) => thesaurus,
            Self::Satellites(_) => KeywordThesaurus::Platforms,
        }
    }

    /// The start of the ids of its field.
    pub fn id(self) -> String {
        match self {
            Self::Keywords(thesaurus) => names(thesaurus).0.to_owned(),
            Self::Satellites(id) => format!("source-{id}-satellites"),
        }
    }

    pub fn read(self, form: Form) -> Vec<Keyword> {
        match self {
            Self::Keywords(thesaurus) => {
                let keywords = form.keywords.read();
                let own = keywords.iter().filter(|it| it.thesaurus == thesaurus);
                own.cloned().collect()
            }
            Self::Satellites(id) => {
                let sources = form.sources.read();
                let source = sources.get(id);
                source.map_or_else(Vec::new, |source| source.satellites.clone())
            }
        }
    }

    /// Changes the list that contains the concepts, maybe among those of other thesauri.
    fn change(self, mut form: Form, change: impl FnOnce(&mut Vec<Keyword>)) {
        match self {
            Self::Keywords(_) => change(&mut form.keywords.write()),
            Self::Satellites(id) => {
                if let Some(source) = form.sources.write().get_mut(id) {
                    change(&mut source.satellites);
                }
            }
        }
    }

    /// Puts other keywords in place of its own.
    fn replace(self, form: Form, own: Vec<Keyword>) {
        let thesaurus = self.thesaurus();
        self.change(form, |keywords| {
            let place = keywords.iter().position(|it| it.thesaurus == thesaurus);
            let place = place.unwrap_or(keywords.len());
            keywords.retain(|it| it.thesaurus != thesaurus);
            keywords.splice(place..place, own);
        });
    }

    /// Adds the concept, or removes everything that stands for it.
    pub fn toggle(self, form: Form, source: &Thesaurus, node: usize) {
        self.change(form, |keywords| {
            source.toggle(keywords, node, self.thesaurus());
        });
    }

    pub fn remove(self, form: Form, keyword: &Keyword) {
        self.change(form, |keywords| keywords.retain(|it| it != keyword));
    }
}

/// The start of the ids and the help for a thesaurus.
fn names(thesaurus: KeywordThesaurus) -> (&'static str, &'static str) {
    match thesaurus {
        KeywordThesaurus::Science => ("thesaurus-science", "help-scienceKeywords-keyword"),
        KeywordThesaurus::Msl => ("msl-keyword", "help-mslKeywords-keyword"),
        KeywordThesaurus::Platforms => ("thesaurus-platforms", "help-gcmd-platforms-keyword"),
        KeywordThesaurus::Instruments => (
            "thesaurus-gcmd-instruments",
            "help-gcmd-instruments-keyword",
        ),
        KeywordThesaurus::Chronostratigraphy => (
            "thesaurus-chronostratigraphy",
            "help-chronostratigraphy-keyword",
        ),
        KeywordThesaurus::Gemet => ("thesaurus-gemet", "help-gemet-keyword"),
    }
}

/// RELMO brings the vocabularies of the multi-scale laboratories along, ERNIE has all others.
const MSL_ADDRESS: &str = "data/thesauri/msl-vocabularies.json";
const THESAURI_ADDRESS: &str = "api/v2/vocabs/thesauri/";
pub const PLATFORMS_ADDRESS: &str = "api/v2/vocabs/thesauri/gcmd-platforms";

/// Splits the path to a concept into the way to it and its own name.
pub fn tag(keyword: &Keyword) -> Tag {
    let (path, text) = match keyword.text.rsplit_once(SEPARATOR) {
        Some((path, text)) => (format!("{} ›", path.replace(SEPARATOR, " › ")), text),
        None => (String::new(), keyword.text.as_str()),
    };
    Tag {
        // The same concept may come from two versions of a vocabulary.
        key: format!("{} {}", keyword.text, keyword.id),
        path,
        text: text.to_owned(),
    }
}

/// How many keywords are chosen, next to the heading.
#[component]
fn Count(count: usize) -> Element {
    let i18n = use_context::<I18n>();
    if count == 0 {
        return rsx! {};
    }
    let text = i18n.count(count, "relmo.tree.selectedOne", "relmo.tree.selectedMany");
    rsx! {
        span { class: "badge badge-brand", "{text}" }
    }
}

#[component]
pub fn MslKeywords() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let thesaurus = KeywordThesaurus::Msl;
    let name = i18n.t("keywords.mslKeywords");
    let keywords = form.keywords.read();
    let own = keywords.iter().filter(|it| it.thesaurus == thesaurus);

    rsx! {
        Section {
            id: "msl-keywords",
            title: name.clone(),
            help: names(thesaurus).1,
            meta: rsx! {
                Count { count: own.count() }
            },
            ThesaurusField {
                basket: Basket::Keywords(thesaurus),
                name,
                address: MSL_ADDRESS,
                is_alone: true,
            }
        }
    }
}

#[component]
pub fn ThesaurusKeywords() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let mut offered = entries(lists.thesauri).to_vec();
    offered.retain(|row| !form.variant.hides(row.thesaurus));
    let has_arrived = lists.thesauri.read().is_some();
    let keywords = form.keywords.read();
    let keywords = keywords
        .iter()
        .filter(|it| it.thesaurus != KeywordThesaurus::Msl);
    let count = keywords.clone().count();
    // A file may contain keywords of a thesaurus that this server does not offer.
    let is_other = |keyword: &Keyword| {
        let is_same = |row: &crate::lists::ThesaurusRow| row.thesaurus == keyword.thesaurus;
        has_arrived && !offered.iter().any(is_same)
    };
    let others: Vec<_> = keywords.filter(|it| is_other(it)).cloned().collect();

    rsx! {
        Section {
            id: "thesauri",
            title: i18n.t("keywords.thesaurus.name"),
            help: "help-thesauriKeywords",
            meta: rsx! {
                Count { count }
            },
            if has_arrived && offered.is_empty() {
                p { class: "empty", {i18n.t("keywords.thesaurus.unavailable")} }
            }
            div { class: "fields",
                for row in offered.iter() {
                    ThesaurusField {
                        key: "{row.file}",
                        class: "lg:col-span-6",
                        basket: Basket::Keywords(row.thesaurus),
                        name: row.name.clone(),
                        address: "{THESAURI_ADDRESS}{row.file}",
                    }
                }
                if !others.is_empty() {
                    Others { keywords: others }
                }
            }
        }
    }
}

/// Keywords that came with a file and can only be removed.
#[component]
fn Others(keywords: Vec<Keyword>) -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    rsx! {
        div { class: "field",
            h3 { class: "field-label", {i18n.t("relmo.tree.others")} }
            div {
                Tags {
                    tags: keywords.iter().map(tag).collect::<Vec<_>>(),
                    onremove: move |index: usize| {
                        let removed = keywords[index].clone();
                        form.keywords.write().retain(|keyword| *keyword != removed);
                    },
                }
            }
        }
    }
}

#[component]
pub fn ThesaurusField(
    basket: Basket,
    name: String,
    address: String,
    #[props(default)] class: &'static str,
    /// Whether the heading of the section already says all that this field could.
    #[props(default)]
    is_alone: bool,
    #[props(default)] placeholder: Option<String>,
    /// What is wrong with the choice, for example that there is none.
    #[props(default)]
    error: Option<String>,
) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut is_open = use_signal(|| false);
    let thesaurus = basket.thesaurus();
    let id = basket.id();
    let query = use_search_text(&id);
    let help = names(thesaurus).1;

    let own = use_memo(move || basket.read(form));
    // The larger ones have several megabytes, so they wait until somebody needs them.
    let mut is_wanted = use_signal(|| false);
    use_effect(move || {
        if !own.read().is_empty() && !*is_wanted.peek() {
            is_wanted.set(true);
        }
    });
    let loaded = use_resource(move || {
        let address = address.clone();
        async move {
            if !is_wanted() {
                return None;
            }
            let parse = match thesaurus {
                KeywordThesaurus::Msl => Thesaurus::parse_msl,
                _ => Thesaurus::parse,
            };
            let text = api::fetch_text(&address).await;
            let parsed = text
                .map_err(|error| error.to_string())
                .and_then(|text| parse(&text).map_err(|error| error.to_string()));
            let branches = form.variant.branches(thesaurus);
            Some(parsed.map(|it| Shared(Rc::new(it.with_branches(branches)))))
        }
    });
    let loaded: ReadSignal<Loaded> = use_memo(move || loaded.read().clone().flatten()).into();
    // Files may name a concept in another way than the thesaurus. Reading the own keywords
    // runs this again after every change.
    use_effect(move || {
        let Some(Ok(Shared(source))) = &*loaded.read() else {
            return;
        };
        let complete = source.complete(&own.read());
        if complete != *own.peek() {
            basket.replace(form, complete);
        }
    });

    // By concept, because a file may name one in another way than the thesaurus.
    let chosen = use_memo(move || match &*loaded.read() {
        Some(Ok(Shared(source))) => {
            let own = own.read();
            own.iter().filter_map(|it| source.find(it)).collect()
        }
        _ => HashSet::new(),
    });

    let typed = query.read();
    let is_searching = typed.trim().chars().count() >= SHORTEST_SEARCH;
    let (found, status) = match &*loaded.read() {
        _ if !is_searching => {
            let hint = too_short(i18n, &typed, SHORTEST_SEARCH);
            (Found::default(), hint)
        }
        None => (Found::default(), Some(i18n.t("relmo.loading"))),
        Some(Err(_)) => (
            Found::default(),
            Some(i18n.t("keywords.thesaurus.unavailable")),
        ),
        Some(Ok(Shared(source))) => {
            let found = source.suggest(&typed, MOST_SUGGESTIONS);
            let is_empty = found.is_empty();
            (found, is_empty.then(|| i18n.t("relmo.tree.none")))
        }
    };
    let total = found.total;
    let found = found.places;
    let suggestions = match &*loaded.read() {
        Some(Ok(Shared(source))) => (found.iter())
            .map(|node| Suggestion {
                text: source.path(*node).replace(SEPARATOR, " › "),
                is_chosen: Some(chosen.read().contains(node)),
                ..Suggestion::default()
            })
            .collect(),
        _ => Vec::new(),
    };
    let tags = own.read().iter().map(tag).collect::<Vec<_>>();
    let button = i18n.t("keywords.thesaurus.button");
    let visit = use_visit();
    let error = visit.show(error).filter(|_| !query.is_pending());
    let is_invalid = query.is_pending() || error.is_some();

    rsx! {
        div { class: "field {class}",
            if !is_alone {
                div { class: "field-head",
                    label { r#for: "{id}", class: "field-label", "{name}" }
                    HelpButton { section: help, about: name.clone() }
                }
            }
            div { class: "flex gap-2",
                div { class: "flex-1 min-w-0",
                    Combobox {
                        id: "{id}",
                        label: "{name}",
                        has_label: !is_alone,
                        value: typed.clone(),
                        suggestions,
                        total,
                        status,
                        placeholder: placeholder.unwrap_or_else(|| i18n.t("keywords.thesaurus.label")),
                        onfocus: move |()| is_wanted.set(true),
                        is_invalid,
                        described_by: described_by(&id, is_invalid, false),
                        oninput: move |text| query.write(text),
                        onleave: move |()| async move {
                            query.leave().await;
                            visit.leave().await;
                        },
                        onchoose: move |index: usize| {
                            if let Some(Ok(Shared(source))) = &*loaded.read() {
                                basket.toggle(form, source, found[index]);
                            }
                            query.write(String::new());
                        },
                    }
                }
                button {
                    id: "{id}-open",
                    r#type: "button",
                    class: "{BUTTON} max-sm:px-2.5",
                    "aria-haspopup": "dialog",
                    "aria-label": "{button}: {name}",
                    title: "{button}",
                    onclick: move |_| {
                        is_wanted.set(true);
                        is_open.set(true);
                        // The dialog has a search of its own.
                        query.write(String::new());
                    },
                    Glyph { icon: Icon::Tree }
                    span { class: "max-sm:sr-only", "{button}" }
                }
            }
            div { class: "field-notes",
                PendingSearch { text: query }
                if let Some(error) = error {
                    ErrorText { id: "{id}", text: error }
                }
                Tags {
                    tags,
                    onremove: move |index: usize| {
                        let removed = own.peek()[index].clone();
                        basket.remove(form, &removed);
                        assistant.focus(basket.id());
                    },
                }
            }
        }
        if is_open() {
            TreeDialog {
                basket,
                name: name.clone(),
                loaded,
                onretry: move |()| {
                    // Two changes, so that the resource starts again.
                    is_wanted.set(false);
                    is_wanted.set(true);
                },
                onclose: move |()| {
                    is_open.set(false);
                    assistant.focus(format!("{}-open", basket.id()));
                },
            }
        }
    }
}
