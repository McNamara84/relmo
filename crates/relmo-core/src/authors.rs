//! The ordered list of authors as the form edits it.

use crate::dataset::{Author, Party, Person, Reachability};
use crate::list::Keyed;

impl Author {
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

    /// The type can only change while no detail would get lost. Affiliations stay.
    pub fn can_switch_type(&self) -> bool {
        match &self.party {
            Party::Person(person) => {
                *person == Person::default()
                    && !self.is_contact
                    && self.reachability == Reachability::default()
            }
            Party::Institution { name } => name.trim().is_empty(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuthorList {
    entries: Vec<Keyed<Author>>,
    next_id: u32,
}

impl AuthorList {
    pub fn entries(&self) -> &[Keyed<Author>] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contacts(&self) -> usize {
        self.entries.iter().filter(|entry| entry.is_contact).count()
    }

    pub fn position(&self, id: u32) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    pub fn get(&self, id: u32) -> Option<&Author> {
        self.position(id).map(|index| &self.entries[index].value)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Author> {
        self.position(id)
            .map(|index| &mut self.entries[index].value)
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
        let value = Author::new(party);
        self.entries.push(Keyed { id, value });
        id
    }

    pub fn remove(&mut self, id: u32) -> Option<Author> {
        self.position(id)
            .map(|index| self.entries.remove(index).value)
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
    use crate::dataset::Affiliation;

    fn names(list: &AuthorList) -> Vec<String> {
        list.entries()
            .iter()
            .map(|entry| entry.party.display_name())
            .collect()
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
        let gfz = Affiliation {
            name: "GFZ".into(),
            ror: "04z8jg394".into(),
        };
        let mut list = AuthorList::default();
        let id = list.add_person();
        list.get_mut(id).unwrap().affiliations.push(gfz.clone());
        assert!(list.switch_type(id));
        assert!(!list.get(id).unwrap().party.is_person());
        assert_eq!(list.get(id).unwrap().affiliations, [gfz]);

        assert!(list.switch_type(id));
        list.edit_person(id, |person| person.orcid = "0000".into());
        assert!(!list.switch_type(id));
        assert!(list.get(id).unwrap().party.is_person());
    }

    #[test]
    fn contacts_are_counted() {
        let mut list = list_of(&["Muster"]);
        assert_eq!(list.contacts(), 0);
        list.get_mut(0).unwrap().is_contact = true;
        assert_eq!(list.contacts(), 1);
    }

    #[test]
    fn names_and_initials() {
        let mut list = list_of(&["Muster"]);
        list.edit_person(0, |person| person.first_name = "Erika".into());
        assert_eq!(list.entries()[0].party.display_name(), "Muster, Erika");
        assert_eq!(list.entries()[0].initials(), "EM");
        let id = list.add_institution();
        assert_eq!(list.get(id).unwrap().initials(), "");
        list.get_mut(id).unwrap().party = Party::Institution {
            name: "GFZ Data Services".into(),
        };
        assert_eq!(list.get(id).unwrap().initials(), "GD");
    }
}
