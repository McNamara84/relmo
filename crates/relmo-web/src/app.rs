//! Root of the user interface.

use dioxus::prelude::*;

use relmo_core::config::{ClientConfig, Part};
use relmo_core::submission::{Event, EventKind};

use crate::actions::ActionBar;
use crate::coverage::Coverages;
use crate::dates::Dates;
use crate::descriptions::Descriptions;
use crate::drafts::{Drafts, RestoreDialog};
use crate::footer::Footer;
use crate::form::{Form, Group};
use crate::free_keywords::FreeKeywords;
use crate::funding::FundingReferences;
use crate::gravity::{Characteristics, Definition, Details};
use crate::guide::{Text, TextPage};
use crate::header::Header;
use crate::help::{Help, HelpDialog};
use crate::i18n::I18n;
use crate::instruments::Instruments;
use crate::keywords::{MslKeywords, ThesaurusKeywords};
use crate::laboratories::{KnownLaboratories, Laboratories};
use crate::lists::Lists;
use crate::people::People;
use crate::related_work::RelatedWorks;
use crate::resource::ResourceInformation;
use crate::rights::{LicensesAndRights, Rights};
use crate::sources::DataSources;
use crate::theme::Theme;
use crate::ui::{Assistant, Notices};
use crate::{api, browser};

#[component]
pub fn App() -> Element {
    let config = use_hook(browser::config);
    let text = use_hook(|| Text::of_view(&browser::view()));
    Theme::provide();
    Assistant::provide();
    Lists::provide();
    Help::provide();
    let (i18n, loading) = I18n::provide(config.languages.clone());

    if !i18n.is_ready() {
        let failed = matches!(&*loading.read(), Some(Err(_)));
        return rsx! {
            div { class: "boot",
                if failed {
                    // No translation is available at this point.
                    p { role: "alert", "RELMO could not be loaded. Please reload the page. / RELMO konnte nicht geladen werden. Bitte laden Sie die Seite neu." }
                } else {
                    div { class: "boot-bar" }
                }
            }
        };
    }

    rsx! {
        Header { config: config.clone(), text }
        match text {
            Some(text) => rsx! {
                TextPage { text, config: config.clone() }
            },
            None => rsx! {
                FormPage { config: config.clone() }
            },
        }
        Footer { version: config.version }
        Notices {}
    }
}

#[component]
fn FormPage(config: ClientConfig) -> Element {
    let i18n = use_context::<I18n>();
    let form = Form::provide(config.variant);
    Rights::provide();
    KnownLaboratories::provide();
    let drafts = Drafts::provide();
    use_future(move || async move {
        // One after the other, because the first answer gives the browser its number.
        let _ = api::start().await;
        drafts.look().await;
        api::log(Event {
            kind: EventKind::PageLoaded,
            status: String::new(),
            seconds: None,
        })
        .await;
    });
    let has = |part| form.parts.read().contains(&part);
    rsx! {
        main { id: "form", class: "page-width page-main", tabindex: "-1",
            p { class: "notice", {i18n.t("alerts.languageWarning")} }
            ResourceInformation {}
            People { group: Group::Authors, config: config.clone() }
            if has(Part::GravityModel) {
                Definition {}
                Details {}
                Characteristics {}
                DataSources {}
            }
            People { group: Group::Contributors, config: config.clone() }
            if has(Part::Laboratories) {
                Laboratories {}
            }
            Descriptions {}
            if has(Part::MslKeywords) {
                MslKeywords {}
            }
            ThesaurusKeywords {}
            FreeKeywords {}
            Dates {}
            if has(Part::Coverage) {
                Coverages { config: config.clone() }
            }
            if has(Part::Instruments) {
                Instruments {}
            }
            RelatedWorks {}
            FundingReferences { config: config.clone() }
            LicensesAndRights {}
        }
        ActionBar { config: config.clone() }
        RestoreDialog {}
        HelpDialog { config }
    }
}
