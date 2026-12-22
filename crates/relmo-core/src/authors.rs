//! The ordered list of authors: persons and institutions.

use serde::{Deserialize, Serialize};

use crate::{orcid, text};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub last_name: String,
    pub first_name: String,
    pub orcid: String,
    pub is_contact: bool,
    pub email: String,
    pub website: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Party {
    Person(Person),
    Institution { name: String },
}

impl Party {
    pub fn is_person(&self) -> bool {
        matches!(self, Self::Person(_))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Author {
    /// Identifies the entry while it moves through the list. Not part of the metadata.
    pub id: u32,
    pub party: Party,
    pub affiliations: Vec<String>,
}

/// A field with a value that cannot be exported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    LastName,
    FirstName,
    OrcidFormat,
    OrcidChecksum,
    Email,
    Website,
    InstitutionName,
}

impl Issue {
    /// Key of the message in ELMO's language files.
    pub fn message_key(self) -> &'static str {
        match self {
            Self::LastName => "general.lastNameInvalid",
            Self::FirstName => "general.firstNameInvalid",
            Self::OrcidFormat => "general.orcidInvalid",
            Self::OrcidChecksum => "general.orcidChecksumInvalid",
            Self::Email => "contactPersons.emailInvalid",
            Self::Website => "contactPersons.websiteInvalid",
            Self::InstitutionName => "authors.InstitutionsNameInvalid",
        }
    }
}

impl Author {
    /// "Muster, Erika" for persons, the name for institutions, empty when nothing is entered.
    pub fn display_name(&self) -> String {
        match &self.party {
            Party::Person(person) => [person.last_name.trim(), person.first_name.trim()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            Party::Institution { name } => name.trim().to_owned(),
        }
    }

    /// Up to two letters for the round badge in front of the name.
    pub fn initials(&self) -> String {
        let first_letter = |value: &str| value.trim().chars().next();
        match &self.party {
            Party::Person(person) => [&person.first_name, &person.last_name]
                .into_iter()
                .filter_map(|name| first_letter(name))
                .collect::<String>()
                .to_uppercase(),
            Party::Institution { name } => name
                .split_whitespace()
                .filter_map(first_letter)
                .take(2)
                .collect::<String>()
                .to_uppercase(),
        }
    }

    pub fn is_contact(&self) -> bool {
        matches!(&self.party, Party::Person(person) if person.is_contact)
    }

    /// The type can only change while no detail would get lost. Affiliations stay.
    pub fn can_switch_type(&self) -> bool {
        match &self.party {
            Party::Person(person) => {
                *person
                    == Person {
                        is_contact: person.is_contact,
                        ..Person::default()
                    }
            }
            Party::Institution { name } => name.trim().is_empty(),
        }
    }

    pub fn issues(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        match &self.party {
            Party::Person(person) => {
                let last_name = person.last_name.trim();
                if last_name.is_empty() || !text::is_person_name(last_name) {
                    issues.push(Issue::LastName);
                }
                if !text::is_person_name(&person.first_name) {
                    issues.push(Issue::FirstName);
                }
                if !person.orcid.is_empty() {
                    match orcid::validate(&person.orcid) {
                        Ok(()) => {}
                        Err(orcid::OrcidError::Format) => issues.push(Issue::OrcidFormat),
                        Err(orcid::OrcidError::Checksum) => issues.push(Issue::OrcidChecksum),
                    }
                }
                if person.is_contact {
                    if !text::is_email(person.email.trim()) {
                        issues.push(Issue::Email);
                    }
                    let website = person.website.trim();
                    if !website.is_empty() && !text::is_website(website) {
                        issues.push(Issue::Website);
                    }
                }
            }
            Party::Institution { name } => {
                if name.trim().is_empty() {
                    issues.push(Issue::InstitutionName);
                }
            }
        }
        issues
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AuthorList {
    entries: Vec<Author>,
    next_id: u32,
}

impl AuthorList {
    pub fn entries(&self) -> &[Author] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contacts(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.is_contact())
            .count()
    }

    pub fn position(&self, id: u32) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    pub fn get(&self, id: u32) -> Option<&Author> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Author> {
        self.entries.iter_mut().find(|entry| entry.id == id)
    }

    /// Changes the person behind `id`. Does nothing for institutions.
    pub fn edit_person(&mut self, id: u32, change: impl FnOnce(&mut Person)) {
        if let Some(Author {
            party: Party::Person(person),
            ..
        }) = self.get_mut(id)
        {
            change(person);
        }
    }

    pub fn add_person(&mut self) -> u32 {
        self.add(Party::Person(Person::default()))
    }

    pub fn add_institution(&mut self) -> u32 {
        self.add(Party::Institution {
            name: String::new(),
        })
    }

    fn add(&mut self, party: Party) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.entries.push(Author {
            id,
            party,
            affiliations: Vec::new(),
        });
        id
    }

    pub fn remove(&mut self, id: u32) -> Option<Author> {
        self.position(id).map(|index| self.entries.remove(index))
    }

    /// Moves an entry so that it ends up at `index`, and returns its new index.
    pub fn move_to(&mut self, id: u32, index: usize) -> Option<usize> {
        let from = self.position(id)?;
        let to = index.min(self.entries.len() - 1);
        let entry = self.entries.remove(from);
        self.entries.insert(to, entry);
        Some(to)
    }

    /// Changes between person and institution, as far as [`Author::can_switch_type`] allows it.
    pub fn switch_type(&mut self, id: u32) -> bool {
        let Some(entry) = self.get_mut(id).filter(|entry| entry.can_switch_type()) else {
            return false;
        };
        entry.party = if entry.party.is_person() {
            Party::Institution {
                name: String::new(),
            }
        } else {
            Party::Person(Person::default())
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &AuthorList) -> Vec<String> {
        list.entries().iter().map(Author::display_name).collect()
    }

    fn list_of(names: &[&str]) -> AuthorList {
        let mut list = AuthorList::default();
        for name in names {
            let id = list.add_person();
            list.edit_person(id, |person| person.last_name = (*name).to_owned());
        }
        list
    }

    #[test]
    fn entries_move_in_both_directions() {
        let mut list = list_of(&["A", "B", "C", "D"]);
        assert_eq!(list.move_to(0, 2), Some(2));
        assert_eq!(names(&list), ["B", "C", "A", "D"]);
        assert_eq!(list.move_to(3, 0), Some(0));
        assert_eq!(names(&list), ["D", "B", "C", "A"]);
        assert_eq!(list.move_to(3, 99), Some(3));
        assert_eq!(names(&list), ["B", "C", "A", "D"]);
        assert_eq!(list.move_to(42, 0), None);
    }

    #[test]
    fn ids_are_not_reused() {
        let mut list = list_of(&["A", "B"]);
        list.remove(1);
        assert_eq!(list.add_person(), 2);
    }

    #[test]
    fn type_switches_only_without_details() {
        let mut list = AuthorList::default();
        let id = list.add_person();
        list.get_mut(id).unwrap().affiliations.push("GFZ".into());
        assert!(list.switch_type(id));
        assert!(!list.get(id).unwrap().party.is_person());
        assert_eq!(list.get(id).unwrap().affiliations, ["GFZ"]);

        assert!(list.switch_type(id));
        list.edit_person(id, |person| person.orcid = "0000".into());
        assert!(!list.switch_type(id));
        assert!(list.get(id).unwrap().party.is_person());
    }

    #[test]
    fn contacts_need_an_email_address() {
        let mut list = list_of(&["Muster"]);
        assert!(list.entries()[0].issues().is_empty());
        list.edit_person(0, |person| person.is_contact = true);
        assert_eq!(list.contacts(), 1);
        assert_eq!(list.entries()[0].issues(), [Issue::Email]);
        list.edit_person(0, |person| person.email = "erika@gfz.de".into());
        assert!(list.entries()[0].issues().is_empty());
    }

    #[test]
    fn issues_name_the_wrong_field() {
        let mut list = AuthorList::default();
        let person = list.add_person();
        list.edit_person(person, |person| {
            person.first_name = "Er1ka".into();
            person.orcid = "0000-0002-1825-0098".into();
        });
        assert_eq!(
            list.get(person).unwrap().issues(),
            [Issue::LastName, Issue::FirstName, Issue::OrcidChecksum]
        );
        let institution = list.add_institution();
        assert_eq!(
            list.get(institution).unwrap().issues(),
            [Issue::InstitutionName]
        );
    }

    #[test]
    fn names_and_initials() {
        let mut list = list_of(&["Muster"]);
        list.edit_person(0, |person| person.first_name = "Erika".into());
        assert_eq!(list.entries()[0].display_name(), "Muster, Erika");
        assert_eq!(list.entries()[0].initials(), "EM");
        let id = list.add_institution();
        assert_eq!(list.get(id).unwrap().initials(), "");
        list.get_mut(id).unwrap().party = Party::Institution {
            name: "GFZ Data Services".into(),
        };
        assert_eq!(list.get(id).unwrap().initials(), "GD");
    }
}
