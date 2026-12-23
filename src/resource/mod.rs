//! Resource traits and utilities.
//!
//! Provides the [`Resource`] trait for types that can be stored as resources
//! in an ECS [`World`](crate::world::World), along with a macro for
//! implementing the trait.
//!
//! Resources represent application-wide data rather than data associated
//! with individual entities. A world stores at most one resource of each
//! type, allowing systems to access shared state through resource system
//! parameters.
//!
//! The [`time`], [`input`], [`events`], and [`exit`] modules provide built-in
//! resources for application timing, keyboard input, event handling, and
//! application termination.

/// A type that can be stored as a resource in an ECS world.
///
/// Resources represent application-wide data that is not associated with
/// any particular entity. A world stores at most one resource of each type.
///
/// The trait is a marker trait and imposes no requirements beyond
/// `'static`. Use [`make_resource!`](crate::make_resource) to implement it for one or more types.
pub trait Resource: 'static {}

/// Implements [`Resource`] for one or more types.
///
/// Accepts a comma-separated list of types. Each type must be suitable for
/// use as a resource and must satisfy the trait's `'static` requirement.
///
/// # Example
///
/// ```
/// use worldweft::make_resource;
///
/// struct Score(u32);
/// struct Level(u32);
///
/// make_resource!(Score, Level);
/// ```
#[macro_export]
macro_rules! make_resource {
    ($($ty:ty),* $(,)?) => {
        $(impl $crate::resource::Resource for $ty {})*
    };
}

pub mod time;

pub mod input;

pub mod events;

pub mod exit;
