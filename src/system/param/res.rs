//! Resource access parameters for systems.
//!
//! Provides [`Res`] and [`ResMut`] for accessing resources through shared
//! and mutable system parameters. Both can be wrapped in `Option` to allow
//! systems to access resources that may not be present in the world.
//!
//! All parameters dereference to the underlying resource, allowing systems
//! to use resource values directly.
//!
//! [`Res`] provides shared access while keeping the resource available in
//! the world's storage. [`ResMut`] temporarily removes the resource from
//! storage and restores it when the parameter is dropped, ensuring exclusive
//! access while it is held.
//!
//! Requesting a resource that is not present in the world causes the system
//! to panic when using [`Res`] or [`ResMut`] directly. When wrapped in
//! `Option`, a missing resource results in `None` instead.

use crate::cell::Slot;
use crate::resource::Resource;
use crate::system::access::{ParamAccess, SystemAccess};
use crate::system::param::{SystemParam, SystemParamInternal};
use crate::world::World;
use std::any::type_name;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

/// Provides shared access to a resource.
///
/// Dereferences to the underlying resource value, allowing the resource to
/// be accessed through a shared reference.
///
/// The resource remains in the world's storage while this parameter exists.
/// Multiple systems or parameters can therefore hold shared access to the
/// same resource.
///
/// The resource must be present in the world when the parameter is retrieved.
pub struct Res<T: Resource> {
    /// Shared reference-counted access to the resource value.
    value: Rc<T>,

    /// Keeps the world alive while the resource is borrowed.
    _world: Rc<World>,
}

impl<T: Resource> Deref for Res<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

impl<T: Resource> SystemParam for Res<T> {}
impl<T: Resource> SystemParamInternal for Res<T> {
    fn access(access: &mut SystemAccess) {
        access.push(ParamAccess::of_resource::<T>(type_name::<Res<T>>(), false));
    }

    fn get_param(world: &Rc<World>) -> Self {
        Res {
            value: resource(world).share(),
            _world: Rc::clone(world),
        }
    }
}

impl<T: Resource> SystemParam for Option<Res<T>> {}
impl<T: Resource> SystemParamInternal for Option<Res<T>> {
    fn access(access: &mut SystemAccess) {
        <Res<T>>::access(access);
    }

    fn get_param(world: &Rc<World>) -> Self {
        if world.has_resource::<T>() {
            Some(Res {
                value: resource(world).share(),
                _world: Rc::clone(world),
            })
        } else {
            None
        }
    }
}

/// Provides exclusive mutable access to a resource.
///
/// Dereferences to the underlying resource value, allowing the resource to
/// be read and modified through shared and mutable references.
///
/// The resource is temporarily removed from the world's storage while this
/// parameter exists and is returned when the parameter is dropped. This
/// prevents other system parameters from accessing the resource while it is
/// mutably borrowed.
///
/// The resource must be present in the world when the parameter is retrieved.
pub struct ResMut<T: Resource> {
    /// The temporarily removed resource value.
    ///
    /// Wrapped in `Option` so it can be taken and returned to the world
    /// when this parameter is dropped.
    value: Option<Rc<T>>,

    /// The world to which the resource is returned when this parameter drops.
    world: Rc<World>,
}

impl<T: Resource> Deref for ResMut<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.value.as_ref().expect("resource already returned")
    }
}

impl<T: Resource> DerefMut for ResMut<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.value
            .as_mut()
            .and_then(Rc::get_mut)
            .expect("resource is not uniquely owned")
    }
}

impl<T: Resource> Drop for ResMut<T> {
    /// Returns the temporarily removed resource to the world's storage.
    fn drop(&mut self) {
        if let (Some(slot), Some(value)) = (self.world.resource_slot::<T>(), self.value.take()) {
            slot.put(value);
        }
    }
}

impl<T: Resource> SystemParam for ResMut<T> {}
impl<T: Resource> SystemParamInternal for ResMut<T> {
    fn access(access: &mut SystemAccess) {
        access.push(ParamAccess::of_resource::<T>(type_name::<ResMut<T>>(), true));
    }

    fn get_param(world: &Rc<World>) -> Self {
        ResMut {
            value: Some(resource(world).take()),
            world: Rc::clone(world),
        }
    }
}

impl<T: Resource> SystemParam for Option<ResMut<T>> {}
impl<T: Resource> SystemParamInternal for Option<ResMut<T>> {
    fn access(access: &mut SystemAccess) {
        <ResMut<T>>::access(access);
    }

    fn get_param(world: &Rc<World>) -> Self {
        if world.has_resource::<T>() {
            Some(ResMut {
                value: Some(resource(world).take()),
                world: Rc::clone(world),
            })
        } else {
            None
        }
    }
}

/// Retrieves the storage slot for a resource.
///
/// # Panics
///
/// Panics if the world does not contain the requested resource.
fn resource<T: Resource>(world: &World) -> &Slot<T> {
    world.resource_slot().unwrap_or_else(|| {
        panic!(
            "resource `{}` requested by a system does not exist",
            type_name::<T>()
        )
    })
}
