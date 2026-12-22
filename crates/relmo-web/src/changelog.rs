//! What is new in each version.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::api;
use crate::i18n::I18n;
use crate::ui::{BUTTON_PRIMARY, Busy, Dialog, ExternalLink};

const FILE: &str = "help/changelog.json";
const REPOSITORY: &str = "https://github.com/McNamara84/relmo";

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Changelog {
    releases: Vec<Release>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Release {
    version: String,
    /// Missing as long as the version is not published.
    date: Option<String>,
    sections: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Part {
    title: String,
    entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Entry {
    text: String,
    #[serde(default)]
    editions: Vec<String>,
    #[serde(default)]
    issues: Vec<u32>,
    #[serde(default)]
    pulls: Vec<u32>,
}

#[component]
pub fn ChangelogDialog(onclose: EventHandler<()>) -> Element {
    let i18n = use_context::<I18n>();
    let changelog = use_resource(|| api::fetch::<Changelog>(FILE));
    rsx! {
        Dialog {
            id: "changelog",
            title: i18n.t("modals.changelog.title"),
            onclose,
            footer: rsx! {
                button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| onclose.call(()), {i18n.t("relmo.close")} }
            },
            match &*changelog.read() {
                None => rsx! {
                    Busy { text: i18n.t("modals.changelog.loading") }
                },
                Some(Err(_)) => rsx! {
                    p { class: "notice notice-danger", role: "alert", {i18n.t("modals.changelog.error")} }
                },
                Some(Ok(changelog)) => rsx! {
                    for (index , release) in changelog.releases.iter().enumerate() {
                        details { key: "{release.version}", class: "release", open: index == 0,
                            summary {
                                "{release.version}"
                                span { class: "ml-2 font-normal text-muted",
                                    {release.date.clone().unwrap_or_else(|| i18n.t("relmo.changelog.upcoming"))}
                                }
                            }
                            div { lang: "en",
                                for part in &release.sections {
                                    h3 { key: "{part.title}", class: "mt-3 font-semibold", "{part.title}" }
                                    ul { class: "list-disc pl-6",
                                        for entry in &part.entries {
                                            Line { key: "{entry.text}", entry: entry.clone() }
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn Line(entry: Entry) -> Element {
    let i18n = use_context::<I18n>();
    let editions = entry.editions.iter().map(|edition| match edition.as_str() {
        "all" => "All editions",
        "standard" => "Standard",
        "msl" => "MSL",
        "gem" => "GEM",
        "igsn" => "IGSN",
        other => other,
    });
    let issues = entry.issues.iter().map(|it| ("issues", "Issue", it));
    let pulls = entry.pulls.iter().map(|it| ("pull", "PR", it));
    rsx! {
        li { class: "mt-1",
            for edition in editions {
                span { key: "{edition}", class: "badge mr-1", "{edition}" }
            }
            "{entry.text}"
            for (path , name , number) in issues.chain(pulls) {
                span { key: "{path}-{number}", class: "ml-1",
                    ExternalLink {
                        address: "{REPOSITORY}/{path}/{number}",
                        text: "{name} #{number}",
                        i18n,
                    }
                }
            }
        }
    }
}
