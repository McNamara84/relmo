//! Keywords in the authors' own words, typed one by one or read from a CSV file.

use dioxus::prelude::*;
use relmo_core::search::{self, Found, add_keyword};

use crate::browser;
use crate::combobox::{Combobox, Suggestion, Tag, Tags};
use crate::files::FileField;
use crate::form::Form;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{Lists, entries};
use crate::ui::{Assistant, BUTTON, BUTTON_PRIMARY, Dialog, Section};

const SHORTEST_SEARCH: usize = 3;
const MOST_SUGGESTIONS: usize = 50;
/// Bytes of a CSV file.
const LARGEST_FILE: f64 = 1024.0 * 1024.0;
const EXAMPLE: &str = "Keyword1,Keyword2,Keyword3\n";

#[component]
pub fn FreeKeywords() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let mut assistant = use_context::<Assistant>();
    let mut keywords = form.free_keywords;
    let mut typed = use_signal(String::new);
    let mut is_open = use_signal(|| false);

    let curated = entries(lists.curated_keywords);
    let query = typed.read().trim().to_lowercase();
    let found = if query.chars().count() < SHORTEST_SEARCH {
        Found::default()
    } else {
        let folded: Vec<_> = curated.iter().map(|it| it.to_lowercase()).collect();
        let entries = folded.iter().map(|keyword| (keyword.as_str(), ""));
        search::best(entries, &query, MOST_SUGGESTIONS)
    };
    let total = found.total;
    let found: Vec<_> = (found.places.into_iter())
        .map(|index| curated[index].clone())
        .collect();
    let suggestions = found.iter().map(|text| Suggestion {
        text: text.clone(),
        ..Suggestion::default()
    });
    let mut add = move |text: &str| {
        add_keyword(&mut keywords.write(), text);
        typed.set(String::new());
    };
    let tags = keywords.read();
    let tags = tags.iter().map(|text| Tag {
        key: text.clone(),
        path: String::new(),
        text: text.clone(),
    });
    let tags: Vec<_> = tags.collect();
    let title = i18n.t("keywords.free.title");

    rsx! {
        Section { id: "free-keywords", title: title.clone(), help: "help-freeKeywords",
            div { class: "flex gap-2",
                div { class: "flex-1 min-w-0",
                    Combobox {
                        id: "free-keyword",
                        label: title,
                        value: "{typed}",
                        suggestions: suggestions.collect::<Vec<_>>(),
                        total,
                        placeholder: i18n.t("keywords.free.placeholder"),
                        oninput: move |text: String| {
                            // A comma completes everything in front of it.
                            match text.rsplit_once(',') {
                                Some((complete, rest)) => {
                                    for keyword in search::keywords(complete, &[',']) {
                                        add(&keyword);
                                    }
                                    typed.set(rest.trim_start().to_owned());
                                }
                                None => typed.set(text),
                            }
                        },
                        onchoose: move |index: usize| add(&found[index]),
                        onenter: move |()| {
                            let text = typed.peek().clone();
                            add(&text);
                        },
                        onleave: move |()| async move {
                            browser::pointer_released().await;
                            let text = typed.peek().clone();
                            if !text.trim().is_empty() {
                                add(&text);
                            }
                        },
                    }
                }
                button {
                    id: "free-keywords-csv",
                    r#type: "button",
                    class: "{BUTTON} max-sm:px-2.5",
                    "aria-haspopup": "dialog",
                    title: i18n.t("keywords.free.addCsv"),
                    onclick: move |_| is_open.set(true),
                    Glyph { icon: Icon::Upload }
                    span { class: "max-sm:sr-only", {i18n.t("keywords.free.addCsv")} }
                }
            }
            Tags {
                tags,
                onremove: move |index: usize| {
                    keywords.write().remove(index);
                    assistant.focus("free-keyword");
                },
            }
        }
        if is_open() {
            CsvDialog {
                onclose: move |()| {
                    is_open.set(false);
                    assistant.focus("free-keywords-csv");
                },
            }
        }
    }
}

#[component]
fn CsvDialog(onclose: EventHandler<()>) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut keywords = form.free_keywords;
    let mut found = use_signal(Vec::<String>::new);
    let mut error = use_signal(|| None::<&'static str>);
    let count = found.read().len();

    rsx! {
        Dialog {
            id: "csv",
            title: i18n.t("keywords.free.modalTitle"),
            onclose,
            footer: rsx! {
                button { r#type: "button", class: BUTTON, onclick: move |_| onclose.call(()), {i18n.t("keywords.free.cancel")} }
                button {
                    r#type: "button",
                    class: BUTTON_PRIMARY,
                    disabled: count == 0,
                    onclick: move |_| {
                        for keyword in found.take() {
                            add_keyword(&mut keywords.write(), &keyword);
                        }
                        assistant.notify(false, i18n.fill("relmo.csv.added", &[("count", &count.to_string())]));
                        onclose.call(());
                    },
                    {i18n.t("keywords.free.import")}
                }
            },
            FileField {
                id: "csv-file",
                label: i18n.t("keywords.free.modalDescription"),
                accept: ".csv,text/csv",
                error: error().map(|key| i18n.t(key)),
                onchoose: move |file: web_sys::File| async move {
                    found.write().clear();
                    let is_csv = file.name().to_lowercase().ends_with(".csv");
                    if !is_csv || file.size() > LARGEST_FILE {
                        error.set(Some("relmo.csv.wrongFile"));
                        return;
                    }
                    let text = browser::text_of(&file).await.unwrap_or_default();
                    let keywords = search::csv_keywords(&text);
                    error.set(keywords.is_empty().then_some("relmo.csv.empty"));
                    found.set(keywords);
                },
            }
            p { class: "mt-3 font-semibold", role: "status",
                if count > 0 {
                    {i18n.fill("relmo.csv.found", &[("count", &count.to_string())])}
                }
            }
            p { class: "mt-3 text-muted", {i18n.t("keywords.free.downloadHint")} }
            button {
                r#type: "button",
                class: "{BUTTON} mt-3",
                onclick: move |_| browser::download("example.csv", "text/csv", EXAMPLE),
                Glyph { icon: Icon::Download }
                {i18n.t("keywords.free.downloadSample")}
            }
        }
    }
}
