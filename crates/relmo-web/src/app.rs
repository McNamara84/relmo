//! Root of the user interface.

use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use relmo_core::config::ClientConfig;
use relmo_core::overview::Area;
use relmo_core::submission::{Event, EventKind};
use wasm_bindgen::JsCast;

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
use crate::overview::Overview;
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
    let areas = use_memo(move || Area::shown(&form.parts.read(), form.model().kind));
    // Nobody wants to hear about a mistake in something that is not finished yet.
    let mut busy = use_signal(|| None::<String>);
    rsx! {
        div { class: "page-columns",
            Overview {
                areas,
                institutions_as_contact: config.institutions_as_contact,
                busy,
            }
            main {
                id: "form",
                class: "page-main",
                tabindex: "-1",
                onfocusin: move |event| {
                    let field = event.as_web_event().target().and_then(|it| it.dyn_into::<web_sys::Element>().ok());
                    busy.set(field.map(|field| field.id()));
                },
                onfocusout: move |_| busy.set(None),
                p { class: "notice", {i18n.t("alerts.languageWarning")} }
                for area in areas() {
                    FormSection { key: "{area.id()}", area, config: config.clone() }
                }
            }
        }
        ActionBar { config: config.clone() }
        RestoreDialog {}
        HelpDialog { config }
    }
}

#[component]
fn FormSection(area: Area, config: ClientConfig) -> Element {
    match area {
        Area::Resource => rsx! {
            ResourceInformation {}
        },
        Area::Authors => rsx! {
            People { group: Group::Authors, config }
        },
        Area::Model => rsx! {
            Definition {}
        },
        Area::ModelDetails => rsx! {
            Details {}
        },
        Area::Characteristics => rsx! {
            Characteristics {}
        },
        Area::DataSources => rsx! {
            DataSources {}
        },
        Area::Contributors => rsx! {
            People { group: Group::Contributors, config }
        },
        Area::Laboratories => rsx! {
            Laboratories {}
        },
        Area::Descriptions => rsx! {
            Descriptions {}
        },
        Area::MslKeywords => rsx! {
            MslKeywords {}
        },
        Area::Thesauri => rsx! {
            ThesaurusKeywords {}
        },
        Area::FreeKeywords => rsx! {
            FreeKeywords {}
        },
        Area::Dates => rsx! {
            Dates {}
        },
        Area::Coverage => rsx! {
            Coverages { config }
        },
        Area::Instruments => rsx! {
            Instruments {}
        },
        Area::RelatedWork => rsx! {
            RelatedWorks {}
        },
        Area::Funding => rsx! {
            FundingReferences { config }
        },
        Area::Rights => rsx! {
            LicensesAndRights {}
        },
    }
}
