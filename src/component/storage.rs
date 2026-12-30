//! Sparse-set storage for components.
//!
//! Stores component values by entity slot, providing efficient insertion,
//! removal, and lookup while keeping the dense storage compact.

use crate::cell::Slot;
use crate::component::Component;
use std::any::Any;

const EMPTY: usize = usize::MAX;

/// Stores components of a single type using sparse-set storage.
///
/// Maps entity slots to densely stored component values, allowing efficient
/// lookup, insertion, and removal.
pub struct ComponentStorage<T: Component> {
    sparse: Vec<usize>,
    slots: Vec<usize>,
    values: Vec<Slot<T>>,
}

impl<T: Component> ComponentStorage<T> {
    pub(crate) fn new() -> Self {
        Self {
            sparse: Vec::new(),
            slots: Vec::new(),
            values: Vec::new(),
        }
    }

    pub(crate) fn slots(&self) -> &[usize] {
        &self.slots
    }

    pub(crate) fn dense_index(&self, slot: usize) -> Option<usize> {
        self.sparse
            .get(slot)
            .copied()
            .filter(|&dense| dense != EMPTY)
    }

    pub(crate) fn contains(&self, slot: usize) -> bool {
        self.dense_index(slot).is_some()
    }

    pub(crate) fn cell(&self, slot: usize) -> Option<&Slot<T>> {
        self.dense_index(slot).map(|dense| &self.values[dense])
    }

    pub(crate) fn get_mut(&mut self, slot: usize) -> Option<&mut T> {
        let dense = self.dense_index(slot)?;
        Some(self.values[dense].get_mut())
    }

    pub(crate) fn insert(&mut self, slot: usize, value: T) {
        if let Some(dense) = self.dense_index(slot) {
            *self.values[dense].get_mut() = value;
            return;
        }
        if self.sparse.len() <= slot {
            self.sparse.resize(slot + 1, EMPTY);
        }
        self.sparse[slot] = self.slots.len();
        self.slots.push(slot);
        self.values.push(Slot::new(value));
    }

    pub(crate) fn remove(&mut self, slot: usize) -> bool {
        let Some(dense) = self.dense_index(slot) else {
            return false;
        };
        self.sparse[slot] = EMPTY;
        self.slots.swap_remove(dense);
        self.values.swap_remove(dense);
        if let Some(&moved) = self.slots.get(dense) {
            self.sparse[moved] = dense;
        }
        true
    }
}

pub(crate) trait ErasedStorage {
    fn remove_slot(&mut self, slot: usize);
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Component> ErasedStorage for ComponentStorage<T> {
    fn remove_slot(&mut self, slot: usize) {
        self.remove(slot);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
