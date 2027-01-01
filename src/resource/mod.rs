//! Resource traits and utilities.
//!
//! Provides the [`Resource`] trait for types that can be stored as resources
//! in an ECS [`World`](crate::world::World).
//!
//! Resources represent application-wide data rather than data associated
//! with individual entities. A world stores at most one resource of each
//! type, allowing systems to access shared state through resource system
//! parameters.
//!
//! The [`time`], [`input`], [`events`], and [`exit`] modules provide built-in
//! resources for application timing, keyboard input, event handling, and
//! application termination.
//!
//! Use `#[derive(Resource)]` to implement the [`Resource`] trait automatically.

/// A type that can be stored as a resource in an ECS world.
///
/// Resources represent application-wide data that is not associated with
/// any particular entity. A world stores at most one resource of each type.
///
/// The trait is a marker trait and imposes no requirements beyond
/// `'static`. Use `#[derive(Resource)]` to implement it automatically.
pub trait Resource: 'static {}

pub mod time;

pub mod input;

pub mod events;

pub mod exit;