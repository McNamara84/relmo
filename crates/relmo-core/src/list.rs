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
