//! Root of the user interface.

use dioxus::prelude::*;

use crate::authors::Authors;
use crate::browser;
use crate::coverage::Coverages;
use crate::header::Header;
use crate::i18n::I18n;
use crate::theme::Theme;
use crate::thesaurus::Keywords;
use crate::ui::Assistant;

#[component]
pub fn App() -> Element {
    let config = use_hook(browser::config);
    Theme::provide();
    let assistant = Assistant::provide();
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
            p { class: "notice", {i18n.t("relmo.prototypeNotice")} }
            Authors {}
            Keywords {}
            Coverages { config }
        }
        div { class: "sr-only", role: "status", "aria-live": "polite", {assistant.message()} }
    }
}
