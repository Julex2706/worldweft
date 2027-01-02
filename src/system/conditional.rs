//! Conditional execution of systems.
//!
//! This module provides [`SystemConfig`] for configuring systems with
//! conditions that determine whether they should run, and [`RunIf`] for
//! converting systems into configurable system configurations.
//!
//! Conditions can be combined using logical AND, OR, NOT, and NOR operations.
//! Custom conditions can be defined using closures, with immutable access
//! to the [`World`].
//!
//! # Example
//!
//! ```
//! use worldweft::prelude::*;
//!
//! #[derive(Resource)]
//! struct MyResource;
//! #[derive(Event)]
//! struct MyEvent;
//!
//! fn my_system() {}
//!
//! my_system.run_if()
//!     .has_resource::<MyResource>()
//!     .not(|condition| condition.event_sent::<MyEvent>());
//! ```

use super::{IntoSystem, System};
use crate::helpers::for_each;
use crate::resource::events::Events;
use crate::system::param::internal::SystemParamInternal;
use crate::world::World;
use crate::{Event, Resource};

#[derive(Default)]
enum SystemCondition {
    #[default]
    Always,
    Never,

    Not(Box<SystemCondition>),
    All(Vec<SystemCondition>),
    Any(Vec<SystemCondition>),

    Custom(Box<dyn Fn(&World) -> bool>),
}

#[derive(Copy, Clone, Default)]
enum ImplicitCondition {
    #[default]
    And,
    Or,
}

impl SystemCondition {
    fn evaluate(&self, world: &World) -> bool {
        match self {
            Self::Always => true,
            Self::Never => false,

            Self::Not(condition) => !condition.evaluate(world),
            Self::All(conditions) => conditions.iter().all(|c| c.evaluate(world)),
            Self::Any(conditions) => conditions.iter().any(|c| c.evaluate(world)),

            Self::Custom(condition) => condition(world),
        }
    }

    fn negate(self) -> Self {
        match self {
            Self::Always => Self::Never,
            Self::Never => Self::Always,

            Self::Not(condition) => *condition,
            Self::All(conditions) => Self::Any(conditions.into_iter().map(Self::negate).collect()),
            Self::Any(conditions) => Self::All(conditions.into_iter().map(Self::negate).collect()),

            condition => Self::Not(Box::new(condition)),
        }
    }
}

/// Configuration for a system and the conditions required for its execution.
///
/// A `SystemConfig` is created from a system using [`RunIf::run_if`].
/// Conditions can then be added and combined using the provided methods.
///
/// By default, conditions added directly to the configuration are combined
/// using logical AND.
///
/// # Example
///
/// ```
/// # use worldweft::prelude::*;
/// # #[derive(Resource)] struct MyResource;
/// # #[derive(Event)] struct MyEvent;
/// # fn my_system() {}
/// my_system.run_if()
///     .has_resource::<MyResource>()
///     .event_sent::<MyEvent>();
/// ```
#[derive(Default)]
pub struct SystemConfig {
    system: Option<System>,
    condition: SystemCondition,
    implicit: ImplicitCondition,
}
impl SystemConfig {
    fn implicit(self, new_condition: SystemCondition) -> Self {
        match self.implicit {
            ImplicitCondition::And => self.implicit_and(new_condition),
            ImplicitCondition::Or => self.implicit_or(new_condition),
        }
    }

    fn implicit_and(mut self, new_condition: SystemCondition) -> Self {
        let condition = std::mem::replace(&mut self.condition, SystemCondition::Always);

        self.condition = match (condition, new_condition) {
            (SystemCondition::Always, other) | (other, SystemCondition::Always) => other,

            (SystemCondition::Never, _) | (_, SystemCondition::Never) => SystemCondition::Never,

            (SystemCondition::All(mut left), SystemCondition::All(right)) => {
                left.extend(right);
                SystemCondition::All(left)
            }

            (SystemCondition::All(mut conditions), other)
            | (other, SystemCondition::All(mut conditions)) => {
                conditions.push(other);
                SystemCondition::All(conditions)
            }

            (left, right) => SystemCondition::All(vec![left, right]),
        };

        self
    }

    fn implicit_or(mut self, new_condition: SystemCondition) -> Self {
        let condition = std::mem::replace(&mut self.condition, SystemCondition::Always);

        self.condition = match (condition, new_condition) {
            (SystemCondition::Always, _) | (_, SystemCondition::Always) => SystemCondition::Always,

            (SystemCondition::Never, other) | (other, SystemCondition::Never) => other,

            (SystemCondition::Any(mut left), SystemCondition::Any(right)) => {
                left.extend(right);
                SystemCondition::Any(left)
            }

            (SystemCondition::Any(mut conditions), other)
            | (other, SystemCondition::Any(mut conditions)) => {
                conditions.push(other);
                SystemCondition::Any(conditions)
            }

            (left, right) => SystemCondition::Any(vec![left, right]),
        };

        self
    }

    /// Adds a condition that checks whether a resource of type `R` exists.
    ///
    /// The condition evaluates to `true` when the resource exists.
    ///
    /// Combines this condition with existing conditions using the current
    /// implicit combination mode.
    pub fn has_resource<R: Resource>(self) -> Self {
        self.custom(|world| world.has_resource::<R>())
    }

    /// Adds a condition that checks whether a resource of type `R` exists
    /// and satisfies the provided predicate.
    ///
    /// The predicate receives a reference to the resource and must return
    /// whether the condition is satisfied.
    ///
    /// If the resource does not exist, the condition evaluates to `false`.
    ///
    /// Combines this condition with existing conditions using the current
    /// implicit combination mode.
    pub fn has_resource_and<R: Resource>(self, f: impl Fn(&R) -> bool + 'static) -> Self {
        self.custom(move |world| world.get_resource().is_some_and(|res| f(&res)))
    }

    /// Adds a condition that checks whether an event of type `E` was sent.
    ///
    /// The condition evaluates to `true` when at least one event of type `E`
    /// is present in the event queue.
    ///
    /// Combines this condition with existing conditions using the current
    /// implicit combination mode.
    pub fn event_sent<E: Event>(self) -> Self {
        self.custom(|world| {
            world
                .get_resource::<Events>()
                .is_some_and(|events| events.has::<E>())
        })
    }

    /// Adds a condition that checks whether readable events of type `E`
    /// satisfy the provided predicate.
    ///
    /// The predicate receives an iterator over readable events. Events in
    /// the pending queue are not included.
    ///
    /// If no events of the requested type are readable, the condition
    /// evaluates to `false`.
    ///
    /// Combines this condition with existing conditions using the current
    /// implicit combination mode.
    pub fn event_sent_and<E: Event>(
        self,
        f: impl Fn(&mut dyn Iterator<Item = &E>) -> bool + 'static,
    ) -> Self {
        self.custom(move |world| {
            world.get_resource::<Events>().is_some_and(|events| {
                let mut readable = events.read();
                let Some(first) = readable.next() else {
                    return false;
                };
                f(&mut std::iter::once(first).chain(readable))
            })
        })
    }

    /// Adds the negation of a group of conditions.
    ///
    /// The closure takes a configuration and returns the conditions to negate.
    /// Conditions added inside the group are combined using logical AND.
    /// The negated group is then added to this configuration.
    ///
    /// # Example
    ///
    /// ```ignore
    /// config.not(|condition| {
    ///     condition.has_resource::<A>().event_sent::<B>()
    /// });
    /// ```
    pub fn not(self, f: impl FnOnce(SystemConfig) -> SystemConfig) -> Self {
        let config = f(SystemConfig::default());
        self.implicit(config.condition.negate())
    }

    /// Adds the negation of a group of conditions combined using logical OR.
    ///
    /// The closure takes a configuration and returns conditions combined using
    /// logical OR. The negated group is combined with this configuration using
    /// its current implicit combination mode.
    ///
    /// # Example
    ///
    /// ```
    /// # use worldweft::prelude::*;
    /// # fn my_system() {}
    /// my_system.run_if().nor(|conditions| {
    ///     conditions.custom(|_| false).custom(|_| false)
    /// });
    /// ```
    pub fn nor(self, f: impl FnOnce(SystemConfig) -> SystemConfig) -> Self {
        self.not(|conditions| conditions.any(f))
    }

    /// Adds a group of conditions combined using logical AND.
    ///
    /// The closure takes a configuration and returns conditions combined
    /// using logical AND.
    /// The resulting group is added to this configuration using its current
    /// implicit combination mode.
    pub fn all(self, f: impl FnOnce(SystemConfig) -> SystemConfig) -> Self {
        let config = f(SystemConfig::default());
        self.implicit(config.condition)
    }

    /// Adds a group of conditions combined using logical OR.
    ///
    /// The closure takes a configuration and returns conditions combined
    /// using logical OR.
    /// The resulting group is added to this configuration using its current
    /// implicit combination mode.
    pub fn any(self, f: impl FnOnce(SystemConfig) -> SystemConfig) -> Self {
        let config = f(SystemConfig {
            condition: SystemCondition::Never,
            implicit: ImplicitCondition::Or,
            ..SystemConfig::default()
        });
        self.implicit(config.condition)
    }

    /// Adds a custom condition.
    ///
    /// The closure receives a reference to the [`World`] and must return
    /// whether the system should run.
    ///
    /// The closure must have a `'static` lifetime.
    ///
    /// Combines this condition with existing conditions using the current
    /// implicit combination mode.
    pub fn custom(self, f: impl Fn(&World) -> bool + 'static) -> Self {
        self.implicit(SystemCondition::Custom(Box::new(f)))
    }
}

impl IntoSystem<()> for SystemConfig {
    fn into_system(self) -> System {
        let Self {
            system, condition, ..
        } = self;

        if let Some(mut system) = system {
            Box::new(move |world| {
                if condition.evaluate(world) {
                    system(world);
                }
            })
        } else {
            panic!("Cannot convert a condition-only SystemConfig into a System");
        }
    }
}

/// Converts a system into a [`SystemConfig`] that supports conditional
/// execution.
///
/// The returned configuration can be used to add conditions before the
/// system is registered.
///
/// # Example
///
/// ```
/// # use worldweft::prelude::*;
/// # #[derive(Resource)] struct MyResource;
/// # fn my_system() {}
/// my_system.run_if()
///     .has_resource::<MyResource>();
/// ```
pub trait RunIf<Marker>: IntoSystem<Marker> {
    /// Converts this system into a [`SystemConfig`].
    ///
    /// The resulting configuration initially has no additional conditions,
    /// so the system runs whenever it is executed unless conditions are added.
    fn run_if(self) -> SystemConfig;
}

impl<Func> RunIf<fn()> for Func
where
    Func: IntoSystem<fn()>,
{
    fn run_if(self) -> SystemConfig {
        SystemConfig {
            system: Some(self.into_system()),
            condition: SystemCondition::Always,
            implicit: ImplicitCondition::And,
        }
    }
}

macro_rules! impl_into_system_config {
    ($($P:ident),+) => {
        impl<Func, $($P: SystemParamInternal),+> RunIf<fn($($P,)+)> for Func
        where
            Func: IntoSystem<fn($($P,)+)>,
        {
            fn run_if(self) -> SystemConfig {
                SystemConfig {
                    system: Some(self.into_system()),
                    condition: SystemCondition::Always,
                    implicit: ImplicitCondition::And,
                }
            }
        }
    };
}

for_each!(impl_into_system_config; P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11);
