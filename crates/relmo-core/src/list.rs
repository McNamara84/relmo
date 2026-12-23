//! Entries of a list that keep their identity while they move or change.

use std::ops::{Deref, DerefMut};

/// An entry together with the number that identifies it in the form. The number is
/// not part of the metadata.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keyed<T> {
    pub id: u32,
    pub value: T,
}

impl<T> Deref for Keyed<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for Keyed<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

/// An ordered list as the form edits it.
#[derive(Clone, Debug, PartialEq)]
pub struct Rows<T> {
    entries: Vec<Keyed<T>>,
    next_id: u32,
}

impl<T> Default for Rows<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            next_id: 0,
        }
    }
}

impl<T> FromIterator<T> for Rows<T> {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Self {
        let mut rows = Self::default();
        rows.replace(values);
        rows
    }
}

impl<T> Rows<T> {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Keyed<T>> {
        self.entries.iter()
    }

    pub fn position(&self, id: u32) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    /// The number of the entry at this position.
    pub fn id_at(&self, index: usize) -> Option<u32> {
        self.entries.get(index).map(|entry| entry.id)
    }

    pub fn get(&self, id: u32) -> Option<&T> {
        self.position(id).map(|index| &self.entries[index].value)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut T> {
        self.position(id)
            .map(|index| &mut self.entries[index].value)
    }

    pub fn push(&mut self, value: T) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.entries.push(Keyed { id, value });
        id
    }

    pub fn remove(&mut self, id: u32) -> Option<T> {
        self.position(id)
            .map(|index| self.entries.remove(index).value)
    }

    /// Removes an entry in a way that [`Self::put_back`] can undo.
    pub fn take(&mut self, id: u32) -> Option<(usize, Keyed<T>)> {
        let index = self.position(id)?;
        Some((index, self.entries.remove(index)))
    }

    /// Returns an entry to its old place, or to the end of a list that is shorter now.
    pub fn put_back(&mut self, index: usize, entry: Keyed<T>) {
        let index = index.min(self.entries.len());
        self.entries.insert(index, entry);
    }

    /// Moves an entry so that it ends up at `index`, and returns its new index.
    pub fn move_to(&mut self, id: u32, index: usize) -> Option<usize> {
        let from = self.position(id)?;
        let to = index.min(self.entries.len() - 1);
        let entry = self.entries.remove(from);
        self.entries.insert(to, entry);
        Some(to)
    }

    /// Puts other entries in place of all entries. Numbers are not used again, so nothing
    /// that the form remembers about an old entry can end up at a new one.
    pub fn replace(&mut self, values: impl IntoIterator<Item = T>) {
        self.entries.clear();
        for value in values {
            self.push(value);
        }
    }

    pub fn values(&self) -> Vec<T>
    where
        T: Clone,
    {
        self.entries
            .iter()
            .map(|entry| entry.value.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(values: &[&'static str]) -> Rows<&'static str> {
        values.iter().copied().collect()
    }

    #[test]
    fn a_removed_entry_can_come_back() {
        let mut rows = rows(&["A", "B", "C"]);
        let (index, entry) = rows.take(1).unwrap();
        assert_eq!(rows.values(), ["A", "C"]);
        assert_eq!(rows.take(1), None);
        rows.put_back(index, entry);
        assert_eq!(rows.values(), ["A", "B", "C"]);
        assert_eq!(rows.get(1), Some(&"B"));

        let (index, entry) = rows.take(2).unwrap();
        rows.remove(0);
        rows.remove(1);
        rows.put_back(index, entry);
        assert_eq!(rows.values(), ["C"]);
    }

    #[test]
    fn entries_move_in_both_directions() {
        let mut rows = rows(&["A", "B", "C", "D"]);
        assert_eq!(rows.move_to(0, 2), Some(2));
        assert_eq!(rows.values(), ["B", "C", "A", "D"]);
        assert_eq!(rows.move_to(3, 0), Some(0));
        assert_eq!(rows.values(), ["D", "B", "C", "A"]);
        assert_eq!(rows.move_to(3, 99), Some(3));
        assert_eq!(rows.values(), ["B", "C", "A", "D"]);
        assert_eq!(rows.move_to(42, 0), None);
    }

    #[test]
    fn numbers_are_not_used_again() {
        let mut rows = rows(&["A", "B"]);
        assert_eq!(rows.remove(1), Some("B"));
        assert_eq!(rows.push("C"), 2);
        rows.replace(["D"]);
        assert_eq!(rows.id_at(0), Some(3));
        assert_eq!(rows.get(2), None);
    }
}
