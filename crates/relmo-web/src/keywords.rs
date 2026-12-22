//! Keywords from thesauri, one field for each thesaurus.
//!
//! The vocabularies of the multi-scale laboratories have a section of their own.

use std::collections::HashSet;
use std::rc::Rc;

use dioxus::prelude::*;
use relmo_core::dataset::Keyword;
use relmo_core::thesaurus::{SEPARATOR, Thesaurus};
use relmo_core::vocabulary::KeywordThesaurus;

use crate::api;
use crate::combobox::{Combobox, Suggestion, Tag, Tags};
use crate::form::Form;
use crate::help::HelpButton;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{Lists, entries};
use crate::thesaurus::{Shared, TreeDialog};
use crate::ui::{Assistant, BUTTON, Section};

/// Shorter texts fit to too much.
const SHORTEST_SEARCH: usize = 3;
const MOST_SUGGESTIONS: usize = 50;

/// A thesaurus on its way: nobody needed it yet, it is loading, or this is the result.
pub type Loaded = Option<Result<Shared, String>>;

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

/// Splits the path to a concept into the way to it and its own name.
pub fn tag(keyword: &Keyword) -> Tag {
    let (path, text) = match keyword.text.rsplit_once(SEPARATOR) {
        Some((path, text)) => (format!("{} ›", path.replace(SEPARATOR, " › ")), text),
        None => (String::new(), keyword.text.as_str()),
    };
    Tag {
        key: keyword.text.clone(),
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
    let text = i18n.fill("relmo.tree.selectedCount", &[("count", &count.to_string())]);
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
            ThesaurusField { thesaurus, name, address: MSL_ADDRESS, is_alone: true }
        }
    }
}

#[component]
pub fn ThesaurusKeywords() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let offered = entries(lists.thesauri);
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
            div { class: "flex flex-col gap-6",
                for row in offered.iter() {
                    ThesaurusField {
                        key: "{row.file}",
                        thesaurus: row.thesaurus,
                        name: row.name.clone(),
                        address: "api/v2/vocabs/thesauri/{row.file}",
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
        div {
            h3 { class: "field-label mb-2", {i18n.t("relmo.tree.others")} }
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

#[component]
fn ThesaurusField(
    thesaurus: KeywordThesaurus,
    name: String,
    address: String,
    /// Whether the heading of the section already says all that this field could.
    #[props(default)]
    is_alone: bool,
) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut keywords = form.keywords;
    let mut query = use_signal(String::new);
    let mut is_open = use_signal(|| false);
    let (id, help) = names(thesaurus);

    let own = use_memo(move || {
        let keywords = keywords.read();
        let own = keywords.iter().filter(|it| it.thesaurus == thesaurus);
        own.cloned().collect::<Vec<_>>()
    });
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
            Some(parsed.map(|it| Shared(Rc::new(it))))
        }
    });
    let loaded: ReadSignal<Loaded> = use_memo(move || loaded.read().clone().flatten()).into();
    // Files may name a concept in another way than the thesaurus. As in ELMO, keywords of the
    // multi-scale laboratories keep the version of the vocabulary that they were taken from.
    use_effect(move || {
        if thesaurus == KeywordThesaurus::Msl {
            return;
        }
        let Some(Ok(Shared(source))) = &*loaded.read() else {
            return;
        };
        let known = |keyword: &Keyword| {
            let mut known = source.keyword(source.find(keyword)?, thesaurus);
            if !keyword.language.is_empty() {
                known.language.clone_from(&keyword.language);
            }
            Some(known)
        };
        let mut all = keywords.peek().clone();
        for keyword in all.iter_mut().filter(|it| it.thesaurus == thesaurus) {
            if let Some(known) = known(keyword) {
                *keyword = known;
            }
        }
        // Reading the own keywords runs this again after every change.
        if !own.read().is_empty() && all != *keywords.peek() {
            keywords.set(all);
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

    let typed = query.read().clone();
    let is_searching = typed.trim().chars().count() >= SHORTEST_SEARCH;
    let (found, status) = match &*loaded.read() {
        _ if !is_searching => (Vec::new(), None),
        None => (Vec::new(), Some(i18n.t("relmo.loading"))),
        Some(Err(_)) => (Vec::new(), Some(i18n.t("keywords.thesaurus.unavailable"))),
        Some(Ok(Shared(source))) => {
            let found = source.suggest(&typed, MOST_SUGGESTIONS);
            let is_empty = found.is_empty();
            (found, is_empty.then(|| i18n.t("relmo.tree.none")))
        }
    };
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

    rsx! {
        div { class: "field",
            if !is_alone {
                div { class: "field-head",
                    label { r#for: "{id}", class: "field-label", "{name}" }
                    HelpButton { section: help, about: name.clone() }
                }
            }
            div { class: "flex flex-wrap gap-2",
                div { class: "flex-1 min-w-60",
                    Combobox {
                        id: "{id}",
                        label: "{name}",
                        has_label: !is_alone,
                        value: typed.clone(),
                        suggestions,
                        status,
                        placeholder: i18n.t("keywords.thesaurus.label"),
                        onfocus: move |()| is_wanted.set(true),
                        oninput: move |text| query.set(text),
                        onchoose: move |index: usize| {
                            if let Some(Ok(Shared(source))) = &*loaded.read() {
                                source.toggle(&mut keywords.write(), found[index], thesaurus);
                            }
                            query.set(String::new());
                        },
                    }
                }
                button {
                    id: "{id}-open",
                    r#type: "button",
                    class: BUTTON,
                    "aria-haspopup": "dialog",
                    "aria-label": "{button}: {name}",
                    onclick: move |_| {
                        is_wanted.set(true);
                        is_open.set(true);
                    },
                    Glyph { icon: Icon::Tree }
                    "{button}"
                }
            }
            div { class: "mt-2",
                Tags {
                    tags,
                    onremove: move |index: usize| {
                        let removed = own.read()[index].clone();
                        keywords.write().retain(|keyword| *keyword != removed);
                        assistant.focus(id);
                    },
                }
            }
        }
        if is_open() {
            TreeDialog {
                thesaurus,
                name: name.clone(),
                loaded,
                onretry: move |()| {
                    // Two changes, so that the resource starts again.
                    is_wanted.set(false);
                    is_wanted.set(true);
                },
                onclose: move |()| {
                    is_open.set(false);
                    assistant.focus(format!("{id}-open"));
                },
            }
        }
    }
}
