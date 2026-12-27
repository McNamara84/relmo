//! Authors and contributors as the form edits them.
//!
//! Both lists look the same in the form, so both hold a [`Contributor`]. An author has
//! no roles, except that of the contact person.

use crate::dataset::{Affiliation, Author, Contributor, Institution, Party, Person, Reachability};
use crate::vocabulary::Role;

impl From<Author> for Contributor {
    fn from(author: Author) -> Self {
        Self {
            party: author.party,
            affiliations: author.affiliations,
            roles: Vec::from_iter(author.is_contact.then_some(Role::ContactPerson)),
            reachability: author.reachability,
        }
    }
}

impl From<Contributor> for Author {
    fn from(entry: Contributor) -> Self {
        Self {
            is_contact: entry.is_contact() && entry.party.is_person(),
            party: entry.party,
            affiliations: entry.affiliations,
            reachability: entry.reachability,
        }
    }
}

impl Party {
    pub fn institution() -> Self {
        Self::Institution(Institution::default())
    }

    /// Up to two letters for the round badge in front of the name.
    pub fn initials(&self) -> String {
        let first_letter = |value: &str| value.trim().chars().next();
        match self {
            Self::Person(person) => [&person.first_name, &person.last_name]
                .into_iter()
                .filter_map(|name| first_letter(name))
                .collect::<String>()
                .to_uppercase(),
            Self::Institution(institution) => (institution.name)
                .split_whitespace()
                .filter_map(first_letter)
                .take(2)
                .collect::<String>()
                .to_uppercase(),
        }
    }
}

impl Contributor {
    pub fn new(party: Party) -> Self {
        Self {
            party,
            affiliations: Vec::new(),
            roles: Vec::new(),
            reachability: Reachability::default(),
        }
    }

    /// The type can only change while no detail would get lost. Affiliations stay, and so
    /// do the roles that both types have.
    pub fn can_switch_type(&self) -> bool {
        self.party.is_empty() && !self.is_contact() && self.reachability == Reachability::default()
    }

    /// Changes between person and institution, as far as [`Self::can_switch_type`] allows it.
    pub fn switch_type(&mut self) {
        if self.can_switch_type() {
            self.party = if self.party.is_person() {
                Party::institution()
            } else {
                Party::Person(Person::default())
            };
        }
    }

    /// Adds or takes away a role. The addresses belong to the contact person.
    pub fn set_role(&mut self, role: Role, is_wanted: bool) {
        self.roles.retain(|other| *other != role);
        if is_wanted {
            self.roles.push(role);
        } else if role == Role::ContactPerson {
            self.reachability = Reachability::default();
        }
    }

    /// Adds an affiliation, unless the entry has it already.
    pub fn add_affiliation(&mut self, affiliation: Affiliation) {
        let is_known = self
            .affiliations
            .iter()
            .any(|known| is_same(known, &affiliation));
        if !is_known {
            self.affiliations.push(affiliation);
        }
    }
}

fn is_same(one: &Affiliation, other: &Affiliation) -> bool {
    one.ror == other.ror && one.name.to_lowercase() == other.name.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(last_name: &str, first_name: &str) -> Party {
        Party::Person(Person {
            last_name: last_name.into(),
            first_name: first_name.into(),
            orcid: String::new(),
        })
    }

    #[test]
    fn authors_stay_the_same_in_the_form() {
        let mut author = Author::new(person("Muster", "Erika"));
        author.is_contact = true;
        author.reachability.email = "erika@gfz.de".into();
        let entry = Contributor::from(author.clone());
        assert!(entry.is_contact());
        assert_eq!(Author::from(entry), author);
    }

    #[test]
    fn type_switches_only_without_details() {
        let gfz = Affiliation {
            name: "GFZ".into(),
            ror: "04z8jg394".into(),
        };
        let mut entry = Contributor::new(Party::Person(Person::default()));
        entry.add_affiliation(gfz.clone());
        entry.switch_type();
        assert!(!entry.party.is_person());
        assert_eq!(entry.affiliations, [gfz]);

        let institution = |name: &str, ror: &str| {
            Party::Institution(Institution {
                name: name.into(),
                ror: ror.into(),
            })
        };
        for party in [institution("GFZ", ""), institution("", "04z8jg394")] {
            entry.party = party.clone();
            entry.switch_type();
            assert_eq!(entry.party, party);
        }

        let mut contact = Contributor::new(Party::Person(Person::default()));
        contact.set_role(Role::ContactPerson, true);
        assert!(!contact.can_switch_type());
    }

    #[test]
    fn the_addresses_go_with_the_contact() {
        let mut entry = Contributor::new(person("Muster", ""));
        entry.set_role(Role::ContactPerson, true);
        entry.reachability.email = "erika@gfz.de".into();
        entry.set_role(Role::ContactPerson, false);
        assert_eq!(entry, Contributor::new(person("Muster", "")));
    }

    #[test]
    fn affiliations_are_added_once() {
        let affiliation = |name: &str, ror: &str| Affiliation {
            name: name.into(),
            ror: ror.into(),
        };
        let mut entry = Contributor::new(Party::institution());
        entry.add_affiliation(affiliation("GFZ", ""));
        entry.add_affiliation(affiliation("gfz", ""));
        entry.add_affiliation(affiliation("GFZ", "04z8jg394"));
        assert_eq!(entry.affiliations.len(), 2);
    }

    #[test]
    fn names_and_initials() {
        let party = person("Muster", "Erika");
        assert_eq!(party.display_name(), "Muster, Erika");
        assert_eq!(party.initials(), "EM");
        assert_eq!(Party::institution().initials(), "");
        let institution = Party::Institution(Institution {
            name: "GFZ Data Services".into(),
            ..Institution::default()
        });
        assert_eq!(institution.initials(), "GD");
    }
}
