//! Shows what a file or a published dataset says beyond the fields of the form, and what the
//! form shows in another way.

use dioxus::prelude::*;
use relmo_core::import::LeftOut;

use crate::i18n::I18n;

/// A dataset can have hundreds of related works.
const MOST_VALUES: usize = 5;

#[component]
pub fn LeftOutList(left_out: Vec<LeftOut>) -> Element {
    let i18n = use_context::<I18n>();
    let line = |entry: &LeftOut| {
        let mut values = entry.values.clone();
        let others = values.len().saturating_sub(MOST_VALUES);
        values.truncate(MOST_VALUES);
        if others > 0 {
            values.push(i18n.fill("relmo.leftOut.more", &[("count", &others.to_string())]));
        }
        (i18n.t(entry.detail.message_key()), values.join("; "))
    };
    let (changed, missing): (Vec<_>, Vec<_>) =
        (left_out.iter()).partition(|entry| entry.detail.is_changed());
    let groups = [
        ("left-out", "relmo.leftOut.intro", missing),
        ("changed", "relmo.leftOut.changed", changed),
    ];
    rsx! {
        div { class: "flex flex-col gap-3",
            for (id , intro , entries) in groups {
                if !entries.is_empty() {
                    p { {i18n.t(intro)} }
                    ul { id, class: "list-disc pl-6 flex flex-col gap-1", role: "list",
                        for (name , values) in entries.into_iter().map(line) {
                            li { key: "{name}", class: "break-words",
                                span { class: "font-semibold", "{name}" }
                                if !values.is_empty() {
                                    ": {values}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
