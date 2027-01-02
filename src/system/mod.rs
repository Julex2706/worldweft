//! System registration and conversion.
//!
//! Provides [`IntoSystem`], which converts functions and closures into
//! systems that can be registered with an application.
//!
//! Systems are functions or closures whose parameters determine which
//! resources and components they access and whether those accesses are
//! shared or mutable.
//!
//! When a function or closure is converted into a system, its parameter
//! access requirements are collected and checked for conflicts. Parameters
//! are then retrieved from the world each time the system executes.
//!
//! Implementations support functions and closures with zero or more
//! parameters, up to twelve. The [`param`] module provides the available
//! system parameter types.
//!
//! The [`conditional`] module provides [`RunIf`](conditional::RunIf) and
//! [`SystemConfig`](conditional::SystemConfig) for configuring systems with
//! conditions that determine whether they run.

use crate::helpers::for_each;
use crate::system::access::SystemAccess;
use crate::system::param::internal::SystemParamInternal;
use crate::world::World;
use std::rc::Rc;

/// A type-erased, mutable system that executes against a world.
pub(crate) type System = Box<dyn FnMut(&Rc<World>)>;

/// Converts a function or closure into a system.
///
/// Implementations are provided for functions and closures whose parameters
/// are supported system parameter types. Supported signatures contain up to
/// twelve parameters, including the zero-parameter signature.
///
/// Each parameter declares the access it requires from the world. When the
/// function or closure is converted, these access requirements are collected
/// and checked for conflicts. A conflicting combination of parameters causes
/// the conversion to panic.
///
/// The resulting system retrieves its parameters from the world each time
/// it executes.
///
/// The `Marker` type distinguishes the supported function signatures during
/// conversion.
pub trait IntoSystem<Marker> {
    /// Converts this function or closure into a system.
    ///
    /// Collects the access requirements of the function's parameters and checks
    /// them for conflicts before creating the system.
    ///
    /// # Panics
    ///
    /// Panics if the system's parameters declare conflicting access to the world.
    fn into_system(self) -> System;
}

impl<Func> IntoSystem<fn()> for Func
where
    Func: FnMut() + 'static,
{
    fn into_system(mut self) -> System {
        Box::new(move |_| {
            self();
        })
    }
}

macro_rules! impl_into_system {
    ($($P:ident),+) => {
        impl<Func, $($P: SystemParamInternal),+> IntoSystem<fn($($P,)+)> for Func
        where
            Func: FnMut($($P),+) + 'static,
        {
            fn into_system(mut self) -> System {
                let mut access = SystemAccess::default();
                $($P::access(&mut access);)+
                access.check_conflicts();

                Box::new(move |world| {
                    self($($P::get_param(world)),+);
                })
            }
        }
    };
}

for_each!(impl_into_system; P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11);

pub mod param;

pub mod access;

pub mod conditional;
