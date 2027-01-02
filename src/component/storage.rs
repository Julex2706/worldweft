//! Sparse-set storage for components.
//!
//! Stores component values by entity slot, providing efficient insertion,
//! removal, and lookup while keeping the dense storage compact.
//!
//! Each component storage maintains a sparse index mapping entity slots to
//! dense indices, alongside dense arrays of occupied slots and component
//! values.

use crate::cell::Slot;
use crate::component::Component;
use std::any::Any;
use std::collections::HashMap;

/// Stores components of a single type using sparse-set storage.
///
/// Maps entity slots to densely stored component values, allowing efficient
/// lookup, insertion, and removal.
pub struct ComponentStorage<T: Component> {
    /// Maps occupied entity slots to their dense indices.
    sparse: HashMap<usize, usize>,

    /// Entity slots corresponding to the dense component values.
    slots: Vec<usize>,

    /// Component values stored in dense order.
    values: Vec<Slot<T>>,
}

impl<T: Component> ComponentStorage<T> {
    /// Creates an empty component storage.
    pub(crate) fn new() -> Self {
        Self {
            sparse: HashMap::new(),
            slots: Vec::new(),
            values: Vec::new(),
        }
    }

    /// Returns the entity slots containing components.
    pub(crate) fn slots(&self) -> &[usize] {
        &self.slots
    }

    /// Returns the dense index of the component stored at an entity slot.
    ///
    /// Returns `None` if the slot is outside the sparse array or contains no
    /// component.
    pub(crate) fn dense_index(&self, slot: usize) -> Option<usize> {
        self.sparse
            .get(&slot)
            .copied()
    }

    /// Returns whether a component is stored at an entity slot.
    pub(crate) fn contains(&self, slot: usize) -> bool {
        self.dense_index(slot).is_some()
    }

    /// Returns the dense index of the component stored at an entity slot.
    ///
    /// Returns `None` if no component is stored at the slot.
    pub(crate) fn cell(&self, slot: usize) -> Option<&Slot<T>> {
        self.dense_index(slot).map(|dense| &self.values[dense])
    }

    /// Returns mutable access to the component stored at an entity slot.
    ///
    /// Returns `None` if the slot contains no component.
    pub(crate) fn get_mut(&mut self, slot: usize) -> Option<&mut T> {
        let dense = self.dense_index(slot)?;
        Some(self.values[dense].get_mut())
    }

    /// Inserts a component at an entity slot.
    ///
    /// If a component already exists at the slot, its value is replaced.
    pub(crate) fn insert(&mut self, slot: usize, value: T) {
        if let Some(dense) = self.dense_index(slot) {
            *self.values[dense].get_mut() = value;
            return;
        }

        self.sparse.insert(slot, self.slots.len());
        self.slots.push(slot);
        self.values.push(Slot::new(value));
    }

    /// Removes the component stored at an entity slot.
    ///
    /// Returns `true` if a component was removed, or `false` if the slot
    /// contained no component.
    pub(crate) fn remove(&mut self, slot: usize) -> bool {
        let Some(dense) = self.dense_index(slot) else {
            return false;
        };

        self.slots.swap_remove(dense);
        self.values.swap_remove(dense);

        if let Some(&moved) = self.slots.get(dense) {
            self.sparse.insert(moved, dense);
        }

        true
    }
}

/// Provides type-erased access to component storage.
pub(crate) trait ErasedStorage {
    /// Removes the component stored at an entity slot.
    fn remove_slot(&mut self, slot: usize);

    /// Returns this storage as an immutable `Any` reference.
    fn as_any(&self) -> &dyn Any;

    /// Returns this storage as a mutable `Any` reference.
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
