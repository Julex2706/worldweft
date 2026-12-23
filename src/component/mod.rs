//! Component traits and utilities.
//!
//! Provides the [`Component`] trait for types that can be stored as components
//! in an ECS [`World`](crate::world::World), along with a macro for implementing
//! the trait.
//!
//! Components represent data associated with individual entities. Each
//! component type is stored separately, allowing systems to access entities
//! according to the components they contain.
//!
//! The [`hierarchy`] module provides built-in components for representing
//! parent-child relationships between entities.

/// A type that can be stored as a component in an ECS world.
///
/// Components represent data associated with entities. Each component type
/// is stored independently, allowing systems to query entities based on the
/// types of components they contain.
///
/// The trait is a marker trait and imposes no requirements beyond
/// `'static`. Use [`make_component!`](crate::make_component) to implement it for one or more types.
pub trait Component: 'static {}

/// Implements [`Component`] for one or more types.
///
/// Accepts a comma-separated list of types. Each type must be suitable for
/// use as a component and must satisfy the trait's `'static` requirement.
///
/// # Example
///
/// ```
/// use worldweft::make_component;
///
/// struct Position {
///     x: f32,
///     y: f32,
/// }
///
/// struct Velocity {
///     x: f32,
///     y: f32,
/// }
///
/// make_component!(Position, Velocity);
/// ```
#[macro_export]
macro_rules! make_component {
    ($($ty:ty),* $(,)?) => {
        $(impl $crate::component::Component for $ty {})*
    };
}

pub(crate) mod storage;

pub mod hierarchy;
