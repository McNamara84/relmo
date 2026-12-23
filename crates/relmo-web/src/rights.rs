//! The license. ERNIE decides which ones are allowed for a type of resource.

use std::rc::Rc;

use dioxus::prelude::*;
use relmo_core::dataset::License;
use relmo_core::vocabulary::ResourceType;

use crate::api::{self, Licenses};
use crate::form::Form;
use crate::i18n::I18n;
use crate::lists::Lists;
use crate::ui::{Section, Select};

/// Chosen for new datasets, if it is allowed.
const DEFAULT: &str = "CC-BY-4.0";
/// Stands for a license from a file that is not allowed.
const RETAINED: &str = "retained";

#[derive(Clone, Debug, PartialEq)]
pub enum Offer {
    /// The type of resource is still missing.
    ChooseType,
    Loading,
    Empty,
    Unavailable,
    Allowed(Rc<Vec<License>>),
}

/// Which licenses are allowed at the moment.
#[derive(Clone, Copy, PartialEq)]
pub struct Rights {
    offer: Memo<Offer>,
    answer: Resource<Option<(ResourceType, Result<Licenses, api::Failure>)>>,
    form: Form,
}

impl Rights {
    /// Sets up the context, after the form and the lists.
    pub fn provide() -> Self {
        let form = use_context::<Form>();
        let lists = use_context::<Lists>();
        let mut general = form.general;
        let kind = use_memo(move || general.read().resource_type);
        let answer = use_resource(move || async move {
            let kind = kind()?;
            let rows = lists.resource_types.read().as_ref().map(Rc::clone)?;
            let row = rows.iter().find(|row| row.kind == kind);
            Some(match row {
                Some(row) => (kind, api::licenses(row.id).await),
                // ERNIE does not offer this type, so it does not allow anything for it.
                None => {
                    let allowed = Vec::new();
                    let is_available = true;
                    (
                        kind,
                        Ok(Licenses {
                            allowed,
                            is_available,
                        }),
                    )
                }
            })
        });
        let offer = use_memo(move || {
            let Some(kind) = kind() else {
                return Offer::ChooseType;
            };
            match &*answer.read() {
                Some(Some((of_kind, answer))) if *of_kind == kind => match answer {
                    Ok(answer) if !answer.is_available => Offer::Unavailable,
                    Ok(answer) if answer.allowed.is_empty() => Offer::Empty,
                    Ok(answer) => Offer::Allowed(Rc::new(answer.allowed.clone())),
                    Err(_) => Offer::Unavailable,
                },
                // The answer is still the one for the last type.
                _ => Offer::Loading,
            }
        });
        use_effect(move || {
            let Offer::Allowed(allowed) = &*offer.read() else {
                return;
            };
            let default = (allowed.iter())
                .find(|it| it.is_spdx() && it.identifier.eq_ignore_ascii_case(DEFAULT));
            // What a file says or leaves out stays as it is.
            if (form.is_new)() && general.peek().license.is_none() && default.is_some() {
                general.write().license = default.cloned();
            }
        });
        // Files write the same license in many ways. The dataset gets ERNIE's.
        use_effect(move || {
            let own = general.read().license.clone();
            if let (Offer::Allowed(allowed), Some(own)) = (&*offer.read(), own)
                && let Some(index) = place(&own, allowed)
                && allowed[index] != own
            {
                general.write().license = Some(allowed[index].clone());
            }
        });
        use_context_provider(|| Self {
            offer,
            answer,
            form,
        })
    }

    /// The number of the chosen license in the list, if it is one of the allowed ones.
    fn chosen(self) -> Option<usize> {
        let general = self.form.general.read();
        let license = general.license.as_ref()?;
        let Offer::Allowed(allowed) = &*self.offer.read() else {
            return None;
        };
        place(license, allowed)
    }

    pub fn is_allowed(self) -> bool {
        self.chosen().is_some()
    }

    /// Asks again, after ERNIE has changed its mind.
    pub fn reload(mut self) {
        self.answer.restart();
    }
}

/// Which of the allowed licenses this one is. If several fit, nobody can tell.
fn place(license: &License, allowed: &[License]) -> Option<usize> {
    if let Some(exact) = allowed.iter().position(|it| it == license) {
        return Some(exact);
    }
    let mut same = (allowed.iter().enumerate()).filter(|(_, it)| license.is_same(it));
    match (same.next(), same.next()) {
        (Some((index, _)), None) => Some(index),
        _ => None,
    }
}

#[component]
pub fn LicensesAndRights() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let rights = use_context::<Rights>();
    let mut general = form.general;
    let license = general.read().license.clone();
    let offer = rights.offer.read().clone();
    let chosen = rights.chosen();
    let is_retained = license.is_some() && chosen.is_none();
    let allowed = match &offer {
        Offer::Allowed(allowed) => Rc::clone(allowed),
        _ => Rc::default(),
    };

    let mut options: Vec<_> = (allowed.iter().enumerate())
        .map(|(index, license)| {
            let name = format!("{} ({})", license.name, license.identifier);
            (index.to_string(), name)
        })
        .collect();
    if let Some(license) = license.as_ref().filter(|_| is_retained) {
        let names = [&license.name, &license.identifier, &license.uri];
        let name = names.into_iter().find(|name| !name.is_empty());
        options.push((RETAINED.to_owned(), name.cloned().unwrap_or_default()));
    }
    let state = match &offer {
        Offer::ChooseType => "chooseType",
        Offer::Loading => "loading",
        Offer::Empty => "empty",
        Offer::Unavailable => "unavailable",
        Offer::Allowed(_) if is_retained => "retained",
        Offer::Allowed(_) => "choose",
    };
    let text = |state: &str| i18n.t(&format!("rights.availability.{state}"));

    rsx! {
        Section { id: "rights", title: i18n.t("rights.title"), help: "help-rights",
            Select {
                id: "license",
                label: i18n.t("rights.licenseTitle"),
                value: match chosen {
                    Some(index) => index.to_string(),
                    None if is_retained => RETAINED.to_owned(),
                    None => String::new(),
                },
                options,
                placeholder: if matches!(offer, Offer::Allowed(_)) { text("choose") } else { text(state) },
                required: true,
                disabled: matches!(offer, Offer::ChooseType | Offer::Loading),
                error: license.is_none().then(|| i18n.t("general.pleaseChoose")),
                onchange: move |value: String| {
                    if value != RETAINED {
                        let license = value.parse::<usize>().ok().and_then(|index| allowed.get(index));
                        general.write().license = license.cloned();
                    }
                },
            }
            p { class: "field-hint", role: "status",
                // Otherwise the field itself says so.
                if license.is_some() && state != "choose" {
                    {text(state)}
                }
            }
        }
    }
}
