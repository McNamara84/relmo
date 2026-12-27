//! Authors and contributors: ordered lists of cards for persons and institutions.

use dioxus::prelude::*;
use relmo_core::config::ClientConfig;
use relmo_core::dataset::{Affiliation, Author, Contributor, Institution, Party, Person};
use relmo_core::list::Rows;
use relmo_core::profile::{self, Profile};
use relmo_core::validation::Mistake;
use relmo_core::vocabulary::Role;
use relmo_core::{orcid, ror};

use crate::affiliations::{Affiliations, Search, use_ror};
use crate::cards::{Card, Cards, use_cards};
use crate::combobox::{Combobox, Suggestion, Tag, Tags};
use crate::form::{Form, Group};
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{Lists, entries};
use crate::orcid_search::OrcidSearch;
use crate::ui::{
    AddButton, Assistant, BUTTON, Entries, Field, Input, LONG_LIST, Section, TextField,
    described_by, message, use_visit,
};
use crate::{api, browser};

/// How many authors and contributors together are a contact.
fn contacts(form: Form, config: &ClientConfig) -> usize {
    let count = |rows: &Rows<Contributor>, with_institutions: bool| {
        rows.iter()
            .filter(|entry| entry.is_contact() && (with_institutions || entry.party.is_person()))
            .count()
    };
    count(&form.authors.read(), false)
        + count(&form.contributors.read(), config.institutions_as_contact)
}

fn mistakes(group: Group, entry: &Contributor) -> Vec<Mistake> {
    match group {
        Group::Authors => Author::from(entry.clone()).mistakes(),
        Group::Contributors => entry.mistakes(),
    }
}

#[component]
pub fn People(group: Group, config: ClientConfig) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut list = form.people(group);
    let texts = group.texts();
    let add_button = match group {
        Group::Authors => "authors-add-person",
        Group::Contributors => "contributors-add-person",
    };
    let cards = use_cards(list, group.prefix(), texts, add_button, |entry| {
        entry.party.display_name()
    });
    let count = list.read().len();
    let contacts = contacts(form, &config);
    let is_checked = (form.is_checked)();
    let mut problems = Vec::new();
    if is_checked && group == Group::Authors {
        if count == 0 {
            problems.push(i18n.t(Mistake::AuthorMissing.message_key()));
        }
        if contacts == 0 {
            problems.push(i18n.t(Mistake::ContactMissing.message_key()));
        }
    }
    let mut add = move |party: Party| {
        let field = if party.is_person() {
            "last-name"
        } else {
            "name"
        };
        let id = list.write().push(Contributor::new(party));
        cards.begin(id, field);
    };
    let buttons = |id: Option<&'static str>, described_by: Option<String>| {
        rsx! {
            AddButton {
                id,
                icon: Icon::AddPerson,
                text: i18n.t(&format!("{texts}.person")),
                label: i18n.t(&format!("{texts}.addPerson")),
                described_by,
                onclick: move |()| add(Party::Person(Person::default())),
            }
            AddButton {
                icon: Icon::Institution,
                text: i18n.t(&format!("{texts}.institution")),
                label: i18n.t(&format!("{texts}.addInstitution")),
                onclick: move |()| add(Party::institution()),
            }
        }
    };
    let described_by = (!problems.is_empty()).then(|| format!("{add_button}-error"));

    rsx! {
        Section {
            id: texts,
            title: i18n.t(match group {
                Group::Authors => "authors.stackTitle",
                Group::Contributors => "contributors.title",
            }),
            help: match group {
                Group::Authors => "help-authors",
                Group::Contributors => "help-contributors",
            },
            meta: rsx! {
                Entries { count }
                if contacts > 0 {
                    span { class: "badge badge-brand",
                        Glyph { icon: Icon::Mail, class: "size-4" }
                        {i18n.count(contacts, "authors.contactSingular", "authors.contactPlural")}
                    }
                } else if group == Group::Authors {
                    // Contributors are optional.
                    span { class: if is_checked { "badge badge-danger" } else { "badge badge-warning" },
                        Glyph { icon: Icon::Warning, class: "size-4" }
                        {i18n.t("authors.contactRequired")}
                    }
                }
            },
            actions: buttons(Some(add_button), described_by),
            is_empty: count == 0 && problems.is_empty(),
            if count > 0 {
                ol { class: "flex flex-col gap-2", role: "list",
                    for (index , entry) in list.read().iter().cloned().enumerate() {
                        PersonCard {
                            key: "{entry.id}",
                            cards,
                            group,
                            id: entry.id,
                            index,
                            count,
                            entry: entry.value,
                            institutions_as_contact: config.institutions_as_contact,
                        }
                    }
                }
            }
            if count >= LONG_LIST {
                div { class: "list-end", {buttons(None, None)} }
            }
            if !problems.is_empty() {
                div { id: "{add_button}-error", class: "flex flex-col gap-1",
                    for problem in problems.iter() {
                        p { key: "{problem}", class: "field-error",
                            Glyph { icon: Icon::Warning, class: "size-4 mt-0.5" }
                            span { "{problem}" }
                        }
                    }
                }
            }
        }
    }
}

/// Identifies one entry and changes it.
#[derive(Clone, Copy, PartialEq)]
pub struct Entry {
    pub group: Group,
    pub id: u32,
    list: Signal<Rows<Contributor>>,
}

impl Entry {
    /// The id of an element in this card.
    pub fn part(self, part: &str) -> String {
        format!("{}-{}-{part}", self.group.prefix(), self.id)
    }

    pub fn edit(mut self, change: impl FnOnce(&mut Contributor)) {
        if let Some(entry) = self.list.write().get_mut(self.id) {
            change(entry);
        }
    }

    fn edit_person(self, change: impl FnOnce(&mut Person)) {
        self.edit(|entry| {
            if let Party::Person(person) = &mut entry.party {
                change(person);
            }
        });
    }

    fn edit_institution(self, change: impl FnOnce(&mut Institution)) {
        self.edit(|entry| {
            if let Party::Institution(institution) = &mut entry.party {
                change(institution);
            }
        });
    }

    /// Takes over what ORCID knows. Affiliations stay if ORCID has none.
    pub fn apply(self, orcid: &str, profile: Profile) {
        self.edit_person(|person| {
            person.orcid = orcid.to_owned();
            if !profile.person.last_name.is_empty() {
                person.last_name = profile.person.last_name;
                person.first_name = profile.person.first_name;
            }
        });
        if !profile.affiliations.is_empty() {
            self.edit(|entry| entry.affiliations = profile.affiliations);
        }
    }

    /// The ORCID that is entered at the moment.
    fn orcid(self) -> String {
        let list = self.list.peek();
        let person = list.get(self.id).and_then(|entry| entry.party.person());
        person
            .map(|person| person.orcid.clone())
            .unwrap_or_default()
    }
}

#[component]
fn PersonCard(
    cards: Cards,
    group: Group,
    id: u32,
    index: usize,
    count: usize,
    entry: Contributor,
    institutions_as_contact: bool,
) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let here = Entry {
        group,
        id,
        list: form.people(group),
    };
    let name = match entry.party.display_name() {
        name if name.is_empty() => i18n.t("relmo.entry.unnamed"),
        name => name,
    };
    let mistakes = mistakes(group, &entry);
    let is_open = cards.is_open(id);
    let is_contact = entry.is_contact() && (entry.party.is_person() || institutions_as_contact);

    rsx! {
        Card {
            cards,
            id,
            index,
            count,
            name: name.clone(),
            summary: rsx! {
                Summary {
                    group,
                    entry: entry.clone(),
                    name,
                    is_open,
                    is_incomplete: !mistakes.is_empty(),
                }
            },
            TypeSwitch { here, entry: entry.clone() }
            match entry.party.clone() {
                Party::Person(person) => rsx! {
                    PersonFields { here, person, mistakes: mistakes.clone() }
                },
                Party::Institution(institution) => rsx! {
                    InstitutionFields { here, institution, mistakes: mistakes.clone() }
                },
            }
            match group {
                Group::Authors if entry.party.is_person() => rsx! {
                    div { class: "field lg:col-span-4",
                        label { class: "check field-body",
                            input {
                                r#type: "checkbox",
                                checked: entry.is_contact(),
                                onchange: move |event| {
                                    let is_contact = event.checked();
                                    here.edit(|entry| entry.set_role(Role::ContactPerson, is_contact));
                                },
                            }
                            {i18n.t("authors.contactPersonLabel")}
                        }
                    }
                },
                Group::Authors => rsx! {},
                Group::Contributors => rsx! {
                    Roles {
                        here,
                        roles: entry.roles.clone(),
                        is_person: entry.party.is_person(),
                        institutions_as_contact,
                        error: message(i18n, &mistakes, &[Mistake::Roles]),
                    }
                },
            }
            if is_contact {
                ContactFields { here, entry: entry.clone(), mistakes: mistakes.clone() }
            }
            Affiliations { here, affiliations: entry.affiliations }
        }
    }
}

/// Name, kind and the most important facts, visible while the card is closed.
#[component]
fn Summary(
    group: Group,
    entry: Contributor,
    name: String,
    is_open: bool,
    is_incomplete: bool,
) -> Element {
    let i18n = use_context::<I18n>();
    let initials = entry.party.initials();
    let is_person = entry.party.is_person();
    let texts = group.texts();
    let identifier = entry.party.identifier();
    let scheme = if is_person { "ORCID" } else { "ROR" };
    let facts: Vec<_> = (!identifier.is_empty())
        .then(|| format!("{scheme} {identifier}"))
        .into_iter()
        .chain(entry.affiliations.iter().map(|it| it.name.clone()))
        .collect();
    let facts = facts.join(" · ");
    // Authors have only this one role.
    let roles = entry
        .roles
        .iter()
        .filter(|role| **role != Role::ContactPerson);
    rsx! {
        span { class: "avatar", "aria-hidden": "true",
            if initials.is_empty() {
                Glyph { icon: if is_person { Icon::Person } else { Icon::Institution } }
            } else {
                "{initials}"
            }
        }
        div { class: "min-w-0 flex-1",
            div { class: "flex flex-wrap items-center gap-x-2 gap-y-1",
                span { class: "font-semibold break-words min-w-0", "{name}" }
                span { class: "badge",
                    {i18n.t(&format!("{texts}.{}", if is_person { "person" } else { "institution" }))}
                }
                if entry.is_contact() {
                    span { class: "badge badge-brand",
                        Glyph { icon: Icon::Mail, class: "size-4" }
                        {i18n.t("authors.contactPersonBadge")}
                    }
                }
                if !is_open {
                    for role in roles {
                        span { key: "{role:?}", class: "badge", {role.label()} }
                    }
                    if is_incomplete {
                        span { class: "badge badge-danger",
                            Glyph { icon: Icon::Warning, class: "size-4" }
                            {i18n.t("relmo.entry.incomplete")}
                        }
                    }
                }
            }
            if !is_open && !facts.is_empty() {
                p { class: "mt-0.5 text-sm text-muted break-words", "{facts}" }
            }
        }
    }
}

/// Person or institution. Locked as soon as switching would lose something.
#[component]
fn TypeSwitch(here: Entry, entry: Contributor) -> Element {
    let i18n = use_context::<I18n>();
    let is_person = entry.party.is_person();
    let locked = !entry.can_switch_type();
    let texts = here.group.texts();
    let hint = here.part("type-hint");
    let label = here.part("type-label");

    rsx! {
        div { class: "field md:col-span-3 lg:col-span-5", role: "group", "aria-labelledby": "{label}",
            div { class: "field-head",
                span { id: "{label}", class: "field-label", {i18n.t(&format!("{texts}.typeSwitcherLabel"))} }
            }
            div { class: "segments justify-self-start",
                for (value , icon , key) in [(true, Icon::Person, "person"), (false, Icon::Institution, "institution")] {
                    label { key: "{key}", class: "segment",
                        input {
                            r#type: "radio",
                            class: "sr-only",
                            name: here.part("kind"),
                            checked: is_person == value,
                            disabled: locked && is_person != value,
                            "aria-describedby": locked.then(|| hint.clone()),
                            onchange: move |_| {
                                if is_person != value {
                                    here.edit(Contributor::switch_type);
                                }
                            },
                        }
                        Glyph { icon }
                        {i18n.t(&format!("{texts}.{key}"))}
                    }
                }
            }
            div { class: "field-notes",
                if locked {
                    p { id: "{hint}", class: "field-hint", {i18n.t("authors.typeSwitchLocked")} }
                }
            }
        }
    }
}

#[component]
fn PersonFields(here: Entry, person: Person, mistakes: Vec<Mistake>) -> Element {
    let i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    let mut is_searching = use_signal(|| false);
    // The last ORCID that was looked up or did not come from the keyboard.
    let mut known = use_signal(|| person.orcid.clone());

    let look_up = move |()| {
        let orcid = here.orcid();
        if *known.peek() == orcid || orcid::validate(&orcid).is_err() {
            return;
        }
        known.set(orcid.clone());
        dioxus::core::spawn_forever(async move {
            // Without an answer, everything can still be typed.
            let Ok(record) = api::orcid_record(&orcid).await else {
                return;
            };
            if here.orcid() == orcid {
                here.apply(&orcid, profile::read(&record, &browser::today()));
                assistant.announce(i18n.t("relmo.orcid.applied"));
            }
        });
    };

    rsx! {
        TextField {
            id: here.part("orcid"),
            class: "md:col-span-5 lg:col-span-7",
            label: i18n.t("general.orcid"),
            help: "help-author-orcid",
            value: person.orcid,
            placeholder: "0000-0000-0000-0000",
            hint: i18n.t("relmo.orcid.hint"),
            error: message(i18n, &mistakes, &[Mistake::OrcidFormat, Mistake::OrcidChecksum]),
            oninput: move |value: String| here.edit_person(|person| person.orcid = orcid::format(&value)),
            onleave: look_up,
            button {
                id: here.part("orcid-search"),
                r#type: "button",
                class: "{BUTTON} max-sm:px-2.5",
                "aria-haspopup": "dialog",
                title: i18n.t("orcidSearch.modalTitle"),
                onclick: move |_| is_searching.set(true),
                Glyph { icon: Icon::Search }
                span { class: "max-sm:sr-only", {i18n.t("orcidSearch.modalTitle")} }
            }
        }
        TextField {
            id: here.part("last-name"),
            class: "md:col-span-4",
            label: i18n.t("general.lastName"),
            value: person.last_name.clone(),
            required: true,
            error: message(i18n, &mistakes, &[Mistake::LastName]),
            oninput: move |value| here.edit_person(|person| person.last_name = value),
        }
        TextField {
            id: here.part("first-name"),
            class: "md:col-span-4",
            label: i18n.t("general.firstName"),
            value: person.first_name.clone(),
            error: message(i18n, &mistakes, &[Mistake::FirstName]),
            oninput: move |value| here.edit_person(|person| person.first_name = value),
        }
        if is_searching() {
            OrcidSearch {
                first_name: person.first_name,
                last_name: person.last_name,
                onaccept: move |(orcid, profile): (String, Profile)| {
                    known.set(orcid.clone());
                    here.apply(&orcid, profile);
                    is_searching.set(false);
                    assistant.focus(here.part("last-name"));
                },
                onclose: move |()| {
                    is_searching.set(false);
                    assistant.focus(here.part("orcid-search"));
                },
            }
        }
    }
}

/// The name can be chosen from ROR, which also gives the ID, or typed by hand.
#[component]
fn InstitutionFields(here: Entry, institution: Institution, mistakes: Vec<Mistake>) -> Element {
    let i18n = use_context::<I18n>();
    let visit = use_visit();
    // Only a name that somebody is typing needs suggestions.
    let mut query = use_signal(String::new);
    let search = use_ror(move || query.read().clone());

    let id = here.part("name");
    let label = i18n.t(match here.group {
        Group::Authors => "authorsInstitutions.name",
        Group::Contributors => "contributorInstitutions.organization",
    });
    let error = visit.show(message(i18n, &mistakes, &[Mistake::InstitutionName]));
    let search = search.read();
    let suggestions = search.found().iter().map(|found| Suggestion {
        text: found.name.clone(),
        detail: ror::address(&found.ror),
        ..Suggestion::default()
    });
    let found = search.found().to_vec();
    rsx! {
        Field { id: "{id}", class: "md:col-span-5 lg:col-span-7", label: label.clone(), required: true, error: error.clone(),
            Combobox {
                id: "{id}",
                label,
                has_label: true,
                value: institution.name,
                suggestions: suggestions.collect::<Vec<_>>(),
                status: match &*search {
                    Search::Found(found) if found.is_empty() => Some(i18n.t("relmo.institution.none")),
                    Search::Failed(_) => Some(i18n.t("relmo.institution.failed")),
                    search => search.status(i18n),
                },
                is_required: true,
                is_invalid: error.is_some(),
                described_by: described_by(&id, error.is_some(), false),
                // The ID stays, as it does for affiliations, so the name can be corrected.
                oninput: move |name: String| {
                    query.set(name.clone());
                    here.edit_institution(|institution| institution.name = name);
                },
                onchoose: move |index: usize| {
                    let Affiliation { name, ror } = found[index].clone();
                    query.set(String::new());
                    here.edit_institution(|institution| *institution = Institution { name, ror });
                },
                onleave: move |()| visit.leave(),
            }
        }
        TextField {
            id: here.part("ror"),
            class: "lg:col-span-5",
            label: i18n.t("relmo.institution.ror"),
            help: "help-author-institution-ror",
            value: institution.ror,
            hint: i18n.t("relmo.institution.rorHint"),
            error: message(i18n, &mistakes, &[Mistake::InstitutionRor]),
            oninput: move |value: String| {
                here.edit_institution(|institution| institution.ror = ror::format(&value));
            },
        }
    }
}

#[component]
fn ContactFields(here: Entry, entry: Contributor, mistakes: Vec<Mistake>) -> Element {
    let i18n = use_context::<I18n>();
    rsx! {
        TextField {
            id: here.part("email"),
            class: "md:col-span-4 lg:col-span-6",
            kind: Input::Email,
            label: i18n.t("contactPersons.email"),
            value: entry.reachability.email,
            required: true,
            error: message(i18n, &mistakes, &[Mistake::Email]),
            oninput: move |value| here.edit(|entry| entry.reachability.email = value),
        }
        TextField {
            id: here.part("website"),
            class: "md:col-span-4 lg:col-span-6",
            kind: Input::Url,
            label: i18n.t("contactPersons.website"),
            value: entry.reachability.website,
            error: message(i18n, &mistakes, &[Mistake::Website]),
            oninput: move |value| here.edit(|entry| entry.reachability.website = value),
        }
    }
}

/// What somebody contributed. More than one role is possible.
#[component]
fn Roles(
    here: Entry,
    roles: Vec<Role>,
    is_person: bool,
    institutions_as_contact: bool,
    error: Option<String>,
) -> Element {
    let i18n = use_context::<I18n>();
    let lists = use_context::<Lists>();
    let visit = use_visit();
    let mut query = use_signal(String::new);
    let id = here.part("roles");
    let error = visit.show(error);

    let mut offered = if is_person {
        entries(lists.person_roles).to_vec()
    } else {
        entries(lists.institution_roles).to_vec()
    };
    let can_be_contact = is_person || institutions_as_contact;
    offered.retain(|role| *role != Role::ContactPerson);
    if can_be_contact {
        offered.insert(0, Role::ContactPerson);
    }
    let wanted = query.read().trim().to_lowercase();
    offered.retain(|role| role.label().to_lowercase().contains(&wanted));

    let suggestions = offered.iter().map(|role| Suggestion {
        text: role.label(),
        detail: String::new(),
        is_chosen: Some(roles.contains(role)),
        ..Suggestion::default()
    });
    let tags = roles.iter().map(|role| Tag {
        key: role.as_str().to_owned(),
        text: role.label(),
        ..Tag::default()
    });
    let chosen = roles.clone();
    // Next to the names of a person or the ROR ID of an institution.
    let class = if is_person {
        "lg:col-span-4"
    } else {
        "lg:col-span-7"
    };
    rsx! {
        Field {
            id: "{id}",
            class,
            label: i18n.t("general.roleLabel"),
            required: true,
            error: error.clone(),
            notes: rsx! {
                Tags {
                    tags: tags.collect::<Vec<_>>(),
                    onremove: {
                        let roles = roles.clone();
                        move |index: usize| here.edit(|entry| entry.set_role(roles[index], false))
                    },
                }
            },
            Combobox {
                id: "{id}",
                label: i18n.t("general.roleLabel"),
                has_label: true,
                value: query(),
                suggestions: suggestions.collect::<Vec<_>>(),
                status: offered.is_empty().then(|| i18n.t("relmo.list.none")),
                placeholder: i18n.t("general.choose"),
                is_menu: true,
                is_required: true,
                is_invalid: error.is_some(),
                described_by: described_by(&id, error.is_some(), false),
                oninput: move |value| query.set(value),
                onchoose: move |index: usize| {
                    let role = offered[index];
                    let is_wanted = !chosen.contains(&role);
                    here.edit(|entry| entry.set_role(role, is_wanted));
                    query.set(String::new());
                },
                onleave: move |()| {
                    query.set(String::new());
                    spawn(visit.leave());
                },
            }
        }
    }
}
