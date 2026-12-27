//! Component references that provide shared or exclusive access to stored values.

use crate::component::Component;
use crate::world::World;
use std::any::type_name;
use std::cell::{Ref, RefCell, RefMut};
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

fn taken(value: &str) -> String {
    format!("value `{}` is already mutably borrowed", value)
}

fn shared(value: &str) -> String {
    format!("value `{}` is already borrowed", value)
}

pub(crate) struct Slot<T>(RefCell<Option<Rc<T>>>);

impl<T> Slot<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(RefCell::new(Some(Rc::new(value))))
    }

    pub(crate) fn borrow(&self) -> Ref<'_, T> {
        Ref::map(self.0.borrow(), |value| {
            &**value
                .as_ref()
                .unwrap_or_else(|| panic!("{}", taken(type_name::<T>())))
        })
    }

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

    pub(crate) fn get_mut(&mut self) -> &mut T {
        Rc::get_mut(
            self.0
                .get_mut()
                .as_mut()
                .unwrap_or_else(|| panic!("{}", taken(type_name::<T>()))),
        )
        .unwrap_or_else(|| panic!("{}", shared(type_name::<T>())))
    }

    pub(crate) fn share(&self) -> Rc<T> {
        Rc::clone(
            self.0
                .borrow()
                .as_ref()
                .unwrap_or_else(|| panic!("{}", taken(type_name::<T>()))),
        )
    }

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

    pub(crate) fn put(&self, value: Rc<T>) {
        *self.0.borrow_mut() = Some(value);
    }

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

impl<T: Component> Deref for Exclusive<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.value
            .as_ref()
            .unwrap_or_else(|| panic!("{}", taken(type_name::<T>())))
    }
}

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
