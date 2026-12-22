//! Root of the user interface.

use dioxus::prelude::*;

use crate::browser;
use crate::coverage::Coverages;
use crate::dates::Dates;
use crate::descriptions::Descriptions;
use crate::form::{Form, Group};
use crate::free_keywords::FreeKeywords;
use crate::funding::FundingReferences;
use crate::header::Header;
use crate::help::{Help, HelpDialog};
use crate::i18n::I18n;
use crate::instruments::Instruments;
use crate::keywords::ThesaurusKeywords;
use crate::lists::Lists;
use crate::people::People;
use crate::related_work::RelatedWorks;
use crate::resource::ResourceInformation;
use crate::rights::{LicensesAndRights, Rights};
use crate::theme::Theme;
use crate::ui::{Assistant, Notices};

#[component]
pub fn App() -> Element {
    let config = use_hook(browser::config);
    Theme::provide();
    Assistant::provide();
    Form::provide();
    Lists::provide();
    Rights::provide();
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
        Header { config: config.clone() }
        main { id: "form", class: "page-width page-main", tabindex: "-1",
            p { class: "notice", {i18n.t("alerts.languageWarning")} }
            ResourceInformation {}
            People { group: Group::Authors, config: config.clone() }
            People { group: Group::Contributors, config: config.clone() }
            Descriptions {}
            ThesaurusKeywords {}
            FreeKeywords {}
            Dates {}
            Coverages { config: config.clone() }
            Instruments {}
            RelatedWorks {}
            FundingReferences { config: config.clone() }
            LicensesAndRights {}
        }
        HelpDialog {}
        Notices {}
    }
}
