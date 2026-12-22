//! Dialog that finds the ORCID of a person by name.

use dioxus::prelude::*;
use relmo_core::orcid;
use relmo_core::profile::{self, Hit, Profile};

use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::ui::{Assistant, BUTTON, BUTTON_PRIMARY, Busy, Dialog, ExternalLink, TextField};
use crate::{api, browser};

#[derive(Clone, Debug, PartialEq)]
enum State {
    Idle,
    Running,
    NoName,
    Found(Vec<Hit>),
    Failed,
}

#[component]
pub fn OrcidSearch(
    first_name: String,
    last_name: String,
    onaccept: EventHandler<(String, Profile)>,
    onclose: EventHandler<()>,
) -> Element {
    let i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    let mut first_name = use_signal(|| first_name);
    let mut last_name = use_signal(|| last_name);
    let mut state = use_signal(|| State::Idle);

    let mut search = move || {
        let Some(query) = profile::query(&first_name.peek(), &last_name.peek()) else {
            state.set(State::NoName);
            return;
        };
        state.set(State::Running);
        spawn(async move {
            state.set(match api::orcid_search(&query).await {
                Ok(answer) => State::Found(profile::read_hits(&answer)),
                Err(_) => State::Failed,
            });
        });
    };
    let mut accept = move |orcid: String| {
        state.set(State::Running);
        spawn(async move {
            match api::orcid_record(&orcid).await {
                Ok(record) => onaccept.call((orcid, profile::read(&record, &browser::today()))),
                Err(_) => state.set(State::Failed),
            }
        });
    };

    rsx! {
        Dialog {
            id: "orcid-search",
            title: i18n.t("orcidSearch.modalTitle"),
            class: "dialog-wide",
            onclose,
            footer: rsx! {
                button { r#type: "button", class: BUTTON, onclick: move |_| onclose.call(()), {i18n.t("relmo.close")} }
            },
            div { class: "grid gap-4 sm:grid-cols-[1fr_1fr_auto] sm:items-end",
                onmounted: move |_| assistant.focus("orcid-search-last-name"),
                TextField {
                    id: "orcid-search-last-name",
                    label: i18n.t("orcidSearch.lastName"),
                    value: last_name(),
                    oninput: move |value| last_name.set(value),
                    onenter: move |()| search(),
                }
                TextField {
                    id: "orcid-search-first-name",
                    label: i18n.t("orcidSearch.firstName"),
                    value: first_name(),
                    oninput: move |value| first_name.set(value),
                    onenter: move |()| search(),
                }
                button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| search(),
                    Glyph { icon: Icon::Search }
                    {i18n.t("orcidSearch.searchButton")}
                }
            }
            div { class: "mt-4", role: "status",
                match state() {
                    State::Idle => rsx! {},
                    State::Running => rsx! { Busy { text: i18n.t("orcidSearch.searching") } },
                    State::NoName => rsx! { p { class: "notice notice-warning", {i18n.t("orcidSearch.inputRequired")} } },
                    State::Failed => rsx! { p { class: "notice notice-danger", {i18n.t("orcidSearch.error")} } },
                    State::Found(hits) if hits.is_empty() => rsx! { p { class: "empty", {i18n.t("orcidSearch.noResults")} } },
                    State::Found(hits) => rsx! {
                        h3 { class: "mb-2 font-semibold", {i18n.t("orcidSearch.resultsHeading")} }
                        ul { class: "flex flex-col gap-2", role: "list",
                            for hit in hits {
                                li { key: "{hit.person.orcid}", class: "hit",
                                    div { class: "min-w-0 flex-1 break-words",
                                        p { class: "font-semibold", {hit.person.display_name()} }
                                        p { class: "text-sm",
                                            ExternalLink {
                                                address: format!("https://orcid.org/{}", hit.person.orcid),
                                                text: hit.person.orcid.clone(),
                                                i18n,
                                            }
                                        }
                                        p { class: "text-sm text-muted", {hit.institutions.join(" · ")} }
                                    }
                                    button {
                                        r#type: "button",
                                        class: BUTTON,
                                        "aria-label": format!("{}: {}", i18n.t("orcidSearch.accept"), hit.person.display_name()),
                                        onclick: move |_| accept(orcid::format(&hit.person.orcid)),
                                        {i18n.t("orcidSearch.accept")}
                                    }
                                }
                            }
                        }
                    },
                }
            }
        }
    }
}
