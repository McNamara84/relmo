//! When the data was created and from when on it is public.

use dioxus::prelude::*;
use relmo_core::validation::Mistake;

use crate::form::Form;
use crate::i18n::I18n;
use crate::ui::{Input, Section, TextField, message};

#[component]
pub fn Dates() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut general = form.general;
    let dataset = general.read().clone();
    let mistakes = form.general_mistakes();
    rsx! {
        Section { id: "dates", title: i18n.t("dates.title"), help: "help-dates-fg",
            div { class: "fields",
                TextField {
                    id: "date-created",
                    class: "xs:col-span-2 lg:col-span-3",
                    kind: Input::Date,
                    label: i18n.t("dates.created"),
                    help: "help-date-created",
                    value: dataset.date_created,
                    error: message(i18n, &mistakes, &[Mistake::DateCreated]),
                    oninput: move |date| general.write().date_created = date,
                }
                TextField {
                    id: "embargo-until",
                    class: "xs:col-span-2 lg:col-span-3",
                    kind: Input::Date,
                    label: i18n.t("dates.embargoUntil"),
                    help: "help-date-embargo",
                    value: dataset.embargo_until,
                    error: message(i18n, &mistakes, &[Mistake::EmbargoUntil, Mistake::EmbargoBeforeCreated]),
                    oninput: move |date| general.write().embargo_until = date,
                }
            }
        }
    }
}
