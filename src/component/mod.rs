//! Component traits and utilities.
//!
//! Provides the [`Component`] trait for types that can be stored as components
//! in an ECS [`World`](crate::world::World).
//!
//! Components represent data associated with individual entities. Each
//! component type is stored separately, allowing systems to access entities
//! according to the components they contain.
//!
//! The [`hierarchy`] module provides built-in components for representing
//! parent-child relationships between entities.
//!
//! Use `#[derive(Component)]` to implement the trait automatically.

/// A type that can be stored as a component in an ECS world.
///
/// Components represent data associated with entities. Each component type
/// is stored independently, allowing systems to query entities based on the
/// types of components they contain.
///
/// The trait is a marker trait and imposes no requirements beyond
/// `'static`. Use `#[derive(Component)]` to implement it automatically.
pub trait Component: 'static {}

pub mod storage;

pub mod hierarchy;
