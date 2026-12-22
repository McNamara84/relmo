//! The links at the end of every page.

use dioxus::prelude::*;

use crate::changelog::ChangelogDialog;
use crate::egg::use_egg;
use crate::i18n::I18n;
use crate::ui::{Assistant, ExternalLink};

const LEGAL_NOTICE: &str = "https://dataservices.gfz.de/web/about-us/legal-notice";

#[component]
pub fn Footer(version: String) -> Element {
    let i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    let mut is_open = use_signal(|| false);
    let egg = use_egg();
    rsx! {
        footer { class: "page-footer",
            nav { class: "page-width page-footer-links", "aria-label": i18n.t("relmo.links"),
                ExternalLink { address: LEGAL_NOTICE, text: i18n.t("buttons.legalNotice"), i18n }
                ExternalLink { address: "privacy", text: i18n.t("buttons.PrivacyPolicy"), i18n }
                span {
                    onmouseenter: move |_| egg.pass(),
                    onmouseleave: move |_| egg.pass(),
                    ExternalLink { address: "guide", text: i18n.t("buttons.elmoGuide"), i18n }
                }
                button {
                    id: "changelog-open",
                    r#type: "button",
                    class: "link",
                    "aria-haspopup": "dialog",
                    onclick: move |_| is_open.set(true),
                    {format!("{} {version}", i18n.t("modals.changelog.title"))}
                }
            }
        }
        if is_open() {
            ChangelogDialog {
                onclose: move |()| {
                    is_open.set(false);
                    assistant.focus("changelog-open");
                },
            }
        }
    }
}
