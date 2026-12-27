//! Affiliations of a person or an institution, found in ROR or typed by hand.

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use relmo_core::dataset::Affiliation;
use relmo_core::ror;

use crate::api::{self, Failure};
use crate::combobox::{Combobox, Suggestion};
use crate::form::Form;
use crate::help::HelpButton;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::people::Entry;
use crate::ui::{Assistant, BUTTON, ErrorText, ICON_BUTTON, described_by};

/// Long enough for `EU` or `TU`. The server does not answer to less.
const SHORTEST_SEARCH: usize = 2;
const MOST_RESULTS: usize = 20;
/// Milliseconds without a key press before the server is asked.
const PAUSE: u32 = 250;

/// The result of a search in ROR.
#[derive(Clone, Debug, PartialEq)]
pub enum Search {
    /// There is no text.
    Idle,
    TooShort,
    Running,
    Found(Vec<Affiliation>),
    Failed(Failure),
}

/// Searches ROR for a text, once nobody has typed for a moment.
pub fn use_ror(query: impl Fn() -> String + 'static) -> Memo<Search> {
    let mut answer = use_signal(|| (String::new(), Search::Idle));
    let text = use_memo(move || query().trim().to_owned());
    let wanted = use_memo(move || {
        let text = text.read();
        let is_enough = text.chars().count() >= SHORTEST_SEARCH;
        if is_enough {
            text.clone()
        } else {
            String::new()
        }
    });
    let _search = use_resource(move || {
        let query = wanted();
        async move {
            if query.is_empty() {
                return;
            }
            // A new text cancels this.
            TimeoutFuture::new(PAUSE).await;
            let result = match api::organisations(&query, MOST_RESULTS).await {
                Ok(found) => Search::Found(found),
                Err(failure) => Search::Failed(failure),
            };
            answer.set((query, result));
        }
    });
    use_memo(move || {
        let wanted = wanted.read();
        match &*answer.read() {
            _ if text.read().is_empty() => Search::Idle,
            _ if wanted.is_empty() => Search::TooShort,
            (query, result) if *query == *wanted => result.clone(),
            _ => Search::Running,
        }
    })
}

impl Search {
    pub fn found(&self) -> &[Affiliation] {
        match self {
            Self::Found(found) => found,
            _ => &[],
        }
    }

    /// What to show below the results.
    pub fn status(&self, i18n: I18n) -> Option<String> {
        match self {
            Self::TooShort => {
                let count = [("count", &*SHORTEST_SEARCH.to_string())];
                Some(i18n.fill("relmo.list.tooShort", &count))
            }
            Self::Running => Some(i18n.t("affiliations.loading")),
            Self::Found(found) if found.is_empty() => Some(i18n.t("affiliations.noResults")),
            Self::Failed(_) => Some(i18n.t("affiliations.error")),
            Self::Idle | Self::Found(_) => None,
        }
    }
}

#[component]
pub fn Affiliations(here: Entry, affiliations: Vec<Affiliation>) -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let id = here.part("affiliation");
    let key = (here.group, here.id);

    // The text stays in the shared state, so closing the card does not lose it.
    let text = move || form.open_inputs.read().get(&key).cloned();
    let mut write = move |text: String| {
        let mut inputs = form.open_inputs.write();
        if text.is_empty() {
            inputs.remove(&key);
        } else {
            inputs.insert(key, text);
        }
    };
    let search = use_ror(move || text().unwrap_or_default());
    // An entry that is being changed keeps its place.
    let mut edited = use_signal(|| None::<usize>);
    // Text that is already there was left behind when the card was closed.
    let mut has_left = use_signal(move || form.open_inputs.peek().contains_key(&key));
    let value = text().unwrap_or_default();
    let is_pending = !value.trim().is_empty() && (has_left() || (form.is_checked)());

    let add = {
        let id = id.clone();
        move |affiliation: Affiliation| {
            let place = edited.take();
            here.edit(|entry| match place {
                Some(index) if index < entry.affiliations.len() => {
                    entry.affiliations[index] = affiliation;
                }
                _ => entry.add_affiliation(affiliation),
            });
            write(String::new());
            assistant.focus(id.clone());
        }
    };
    // The exact name of an organisation means that organisation. Another text is a new
    // name for the affiliation that is being changed, whose ROR ID stays.
    let mut add_text = {
        let mut add = add.clone();
        let rors: Vec<String> = affiliations.iter().map(|it| it.ror.clone()).collect();
        move |text: String| {
            let name = text.trim();
            if name.is_empty() {
                return;
            }
            let known = (search.peek().found().iter())
                .find(|found| found.name.eq_ignore_ascii_case(name))
                .cloned();
            let ror = edited.peek().and_then(|index| rors.get(index).cloned());
            add(known.unwrap_or_else(|| Affiliation {
                name: name.to_owned(),
                ror: ror.unwrap_or_default(),
            }));
        }
    };
    let found = search.read().found().to_vec();
    let suggestions = found.iter().map(|affiliation| Suggestion {
        text: affiliation.name.clone(),
        detail: ror::address(&affiliation.ror),
        is_chosen: None,
        ..Suggestion::default()
    });
    let count = affiliations.len();

    rsx! {
        div { class: "field",
            div { class: "field-head",
                label { r#for: "{id}", class: "field-label", {i18n.t("affiliations.title")} }
                HelpButton { section: "help-author-affiliation", about: i18n.t("affiliations.title") }
            }
            // Next to each other, if there is enough space.
            div { class: "flex flex-wrap items-start gap-2",
                if count > 0 {
                    ol { class: "affiliations", role: "list",
                        for (index , affiliation) in affiliations.into_iter().enumerate() {
                            Line {
                                key: "{index}-{affiliation.name}",
                                here,
                                index,
                                count,
                                affiliation: affiliation.clone(),
                                onedit: {
                                    let id = id.clone();
                                    move |()| {
                                        edited.set(Some(index));
                                        write(affiliation.name.clone());
                                        assistant.focus(id.clone());
                                    }
                                },
                                onremove: {
                                    let id = id.clone();
                                    move |()| {
                                        here.edit(|entry| {
                                            entry.affiliations.remove(index);
                                        });
                                        edited.set(None);
                                        assistant.focus(id.clone());
                                    }
                                },
                            }
                        }
                    }
                }
                div { class: "flex flex-wrap gap-2 grow basis-72",
                    div { class: "flex-1 min-w-0",
                        Combobox {
                            id: "{id}",
                            label: i18n.t("affiliations.title"),
                            has_label: true,
                            value: value.clone(),
                            suggestions: suggestions.collect::<Vec<_>>(),
                            status: search.read().status(i18n),
                            placeholder: i18n.t("affiliations.searchPlaceholder"),
                            is_invalid: is_pending,
                            described_by: described_by(&id, is_pending, false),
                            oninput: move |text| {
                                has_left.set(false);
                                write(text);
                            },
                            onchoose: {
                                let mut add = add.clone();
                                move |index: usize| add(found[index].clone())
                            },
                            onenter: {
                                let mut add_text = add_text.clone();
                                let value = value.clone();
                                move |()| add_text(value.clone())
                            },
                            onleave: move |()| async move {
                                crate::browser::pointer_released().await;
                                if let Ok(mut has_left) = has_left.try_write() {
                                    *has_left = true;
                                }
                            },
                        }
                    }
                    if !value.trim().is_empty() {
                        button {
                            r#type: "button",
                            class: BUTTON,
                            onclick: move |_| add_text(value.clone()),
                            Glyph { icon: Icon::Plus }
                            {i18n.t("affiliations.addFreeText")}
                        }
                        button {
                            r#type: "button",
                            class: ICON_BUTTON,
                            "aria-label": i18n.t("affiliations.discard"),
                            title: i18n.t("affiliations.discard"),
                            onclick: {
                                let id = id.clone();
                                move |_| {
                                    edited.set(None);
                                    write(String::new());
                                    assistant.focus(id.clone());
                                }
                            },
                            Glyph { icon: Icon::Close }
                        }
                    }
                }
            }
            div { class: "field-notes",
                if is_pending {
                    ErrorText { id: "{id}", text: i18n.t("affiliations.pending") }
                }
            }
        }
    }
}

#[component]
fn Line(
    here: Entry,
    index: usize,
    count: usize,
    affiliation: Affiliation,
    onedit: EventHandler<()>,
    onremove: EventHandler<()>,
) -> Element {
    let i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    let Affiliation { name, ror } = affiliation;
    let button = |part: &str, index: usize| here.part(&format!("affiliation-{index}-{part}"));
    let mut swap = move |other: usize, part: &str| {
        here.edit(|entry| entry.affiliations.swap(index, other));
        // The buttons at the ends are disabled and cannot keep the focus.
        let part = match part {
            "up" if other == 0 => "down",
            "down" if other + 1 == count => "up",
            part => part,
        };
        assistant.focus(here.part(&format!("affiliation-{other}-{part}")));
    };
    let label = |key: &str| format!("{}: {name}", i18n.t(key));
    rsx! {
        li { class: "affiliation",
            span { class: "min-w-0 grow basis-40 py-1 break-words",
                span { class: "mr-2", "{name}" }
                if !ror.is_empty() {
                    a {
                        class: "link inline-block text-sm",
                        href: "https://ror.org/{ror}",
                        target: "_blank",
                        rel: "noopener noreferrer",
                        "ROR {ror}"
                        span { class: "sr-only", {format!(" ({})", i18n.t("relmo.opensNewTab"))} }
                    }
                }
            }
            span { class: "flex ml-auto",
                if count > 1 {
                    button {
                        id: button("up", index),
                        r#type: "button",
                        class: ICON_BUTTON,
                        disabled: index == 0,
                        "aria-label": label("affiliations.moveUp"),
                        title: i18n.t("affiliations.moveUp"),
                        onclick: move |_| swap(index - 1, "up"),
                        Glyph { icon: Icon::ArrowUp }
                    }
                    button {
                        id: button("down", index),
                        r#type: "button",
                        class: ICON_BUTTON,
                        disabled: index + 1 == count,
                        "aria-label": label("affiliations.moveDown"),
                        title: i18n.t("affiliations.moveDown"),
                        onclick: move |_| swap(index + 1, "down"),
                        Glyph { icon: Icon::ArrowDown }
                    }
                }
                button {
                    r#type: "button",
                    class: ICON_BUTTON,
                    "aria-label": label("affiliations.edit"),
                    title: i18n.t("affiliations.edit"),
                    onclick: move |_| onedit.call(()),
                    Glyph { icon: Icon::Pencil }
                }
                button {
                    r#type: "button",
                    class: "{ICON_BUTTON} icon-button-danger",
                    "aria-label": label("affiliations.remove"),
                    title: i18n.t("affiliations.remove"),
                    onclick: move |_| onremove.call(()),
                    Glyph { icon: Icon::Close }
                }
            }
        }
    }
}
