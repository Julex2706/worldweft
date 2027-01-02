//! Reference wrappers for accessing stored component values.
//!
//! Provides shared and exclusive component references, backed by reference
//! counting and runtime borrow checking.

use crate::component::Component;
use crate::world::World;
use std::any::type_name;
use std::cell::{Ref, RefCell, RefMut};
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

/// Formats the panic message for an exclusively borrowed value.
fn taken(value: &str) -> String {
    format!("value `{}` is already mutably borrowed", value)
}

/// Formats the panic message for an already borrowed value.
fn shared(value: &str) -> String {
    format!("value `{}` is already borrowed", value)
}

/// Stores an optional reference-counted value with runtime borrow checking.
pub(crate) struct Slot<T>(RefCell<Option<Rc<T>>>);

impl<T> Slot<T> {
    /// Creates a slot containing the given value.
    pub(crate) fn new(value: T) -> Self {
        Self(RefCell::new(Some(Rc::new(value))))
    }

    /// Borrows the stored value immutably.
    ///
    /// # Panics
    ///
    /// Panics if the value has been taken from the slot or is currently
    /// mutably borrowed.
    pub(crate) fn borrow(&self) -> Ref<'_, T> {
        Ref::map(self.0.borrow(), |value| {
            &**value
                .as_ref()
                .unwrap_or_else(|| panic!("{}", taken(type_name::<T>())))
        })
    }

    /// Borrows the stored value mutably.
    ///
    /// # Panics
    ///
    /// Panics if the value has been taken from the slot, is already borrowed,
    /// or has outstanding shared references.
    pub(crate) fn borrow_mut(&self) -> RefMut<'_, T> {
        RefMut::map(self.0.borrow_mut(), |value| {
            Rc::get_mut(
                value
                    .as_mut()
                    .unwrap_or_else(|| panic!("{}", taken(type_name::<T>()))),
            )
            .unwrap_or_else(|| panic!("{}", shared(type_name::<T>())))
        })
    }

    /// Returns mutable access when the slot has no outstanding borrows or shares.
    ///
    /// # Panics
    ///
    /// Panics if the value has been taken from the slot or has outstanding
    /// shared references.
    pub(crate) fn get_mut(&mut self) -> &mut T {
        Rc::get_mut(
            self.0
                .get_mut()
                .as_mut()
                .unwrap_or_else(|| panic!("{}", taken(type_name::<T>()))),
        )
        .unwrap_or_else(|| panic!("{}", shared(type_name::<T>())))
    }

    /// Clones the stored value's reference-counted pointer.
    ///
    /// # Panics
    ///
    /// Panics if the value has been taken from the slot or is currently
    /// mutably borrowed.
    pub(crate) fn share(&self) -> Rc<T> {
        Rc::clone(
            self.0
                .borrow()
                .as_ref()
                .unwrap_or_else(|| panic!("{}", taken(type_name::<T>()))),
        )
    }

    /// Takes the stored pointer, requiring exclusive ownership of the value.
    ///
    /// # Panics
    ///
    /// Panics if the value has already been taken, is borrowed, or has
    /// outstanding shared references.
    pub(crate) fn take(&self) -> Rc<T> {
        let mut value = self.0.borrow_mut();
        assert!(
            Rc::get_mut(
                value
                    .as_mut()
                    .unwrap_or_else(|| panic!("{}", taken(type_name::<T>())))
            )
            .is_some(),
            "{}",
            taken(type_name::<T>())
        );
        value
            .take()
            .unwrap_or_else(|| panic!("{}", taken(type_name::<T>())))
    }

    /// Replaces the slot's stored pointer.
    ///
    /// # Panics
    ///
    /// Panics if the slot is currently borrowed.
    pub(crate) fn put(&self, value: Rc<T>) {
        *self.0.borrow_mut() = Some(value);
    }

    /// Consumes the slot and extracts its value, requiring exclusive ownership.
    ///
    /// # Panics
    ///
    /// Panics if the value has been taken from the slot or has outstanding
    /// shared references.
    pub(crate) fn into_inner(self) -> T {
        let value = self
            .0
            .into_inner()
            .unwrap_or_else(|| panic!("{}", taken(type_name::<T>())));
        Rc::try_unwrap(value)
            .ok()
            .unwrap_or_else(|| panic!("{}", shared(type_name::<T>())))
    }
}

/// A shared reference to a component.
///
/// Keeps the component's world alive while the reference exists and prevents
/// mutable access to the component for the duration of the borrow.
pub struct Shared<T: Component> {
    value: Rc<T>,
    _world: Rc<World>,
}

impl<T: Component> Shared<T> {
    /// Creates a shared reference to the component at the given entity slot.
    ///
    /// # Panics
    ///
    /// Panics if the slot does not exist or its value has been taken.
    pub(crate) fn new(world: &Rc<World>, slot: usize) -> Self {
        let value = world
            .storage()
            .and_then(|storage| storage.cell(slot))
            .expect("fetched a slot that does not match the query")
            .share();
        Self {
            value,
            _world: Rc::clone(world),
        }
    }
}

/// # Panics
///
/// Panics if the component value is no longer held by this reference.
impl<T: Component> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

/// An exclusive reference to a component.
///
/// Temporarily takes ownership of the component's value from its storage,
/// allowing mutable access through [`DerefMut`]. The value is returned to
/// its storage when the reference is dropped.
pub struct Exclusive<T: Component> {
    value: Option<Rc<T>>,
    world: Rc<World>,
    slot: usize,
}

impl<T: Component> Exclusive<T> {
    /// Takes exclusive access to the component at the given entity slot.
    ///
    /// # Panics
    ///
    /// Panics if the slot does not exist, its value has been taken, or it has
    /// outstanding shared references.
    pub(crate) fn new(world: &Rc<World>, slot: usize) -> Self {
        let value = world
            .storage()
            .and_then(|storage| storage.cell(slot))
            .expect("fetched a slot that does not match the query")
            .take();
        Self {
            value: Some(value),
            world: Rc::clone(world),
            slot,
        }
    }
}

/// # Panics
///
/// Panics if the component value is no longer held by this reference or
/// has outstanding shared references.
impl<T: Component> Deref for Exclusive<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.value
            .as_ref()
            .unwrap_or_else(|| panic!("{}", taken(type_name::<T>())))
    }
}

/// # Panics
///
/// Panics if the component value is no longer held by this reference or
/// has outstanding shared references.
impl<T: Component> DerefMut for Exclusive<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Rc::get_mut(
            self.value
                .as_mut()
                .unwrap_or_else(|| panic!("{}", taken(type_name::<T>()))),
        )
        .unwrap_or_else(|| panic!("{}", shared(type_name::<T>())))
    }
}

impl<T: Component> Drop for Exclusive<T> {
    /// Returns the component value to its storage when exclusive access ends.
    fn drop(&mut self) {
        let cell = self
            .world
            .storage()
            .and_then(|storage| storage.cell(self.slot));
        if let (Some(cell), Some(value)) = (cell, self.value.take()) {
            cell.put(value);
        }
    }
}
