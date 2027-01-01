//! A small entity component system (ECS) for terminal text games.
//!
//! This crate provides the building blocks for creating and running
//! applications using an entity component system. It separates application
//! state into entities, components, and resources, and uses systems to
//! operate on that state.
//!
//! # Core concepts
//!
//! - **Entities** are identifiers representing individual objects in the
//!   application.
//! - **Components** are data associated with entities. Different component
//!   types can be combined to represent different kinds of objects.
//! - **Resources** are application-wide data stored independently of entities.
//! - **Systems** are functions that access and operate on entities, components,
//!   and resources.
//! - **Events** allow systems to communicate by sending and receiving typed
//!   messages.
//! - **Plugins** provide reusable extensions that configure an application.
//!
//! The [`App`](app::App) type provides the entry point for configuring and
//! running an application. Its [`World`](world::World) stores entities, components,
//! and resources, while systems perform the application's logic.
//!
//! # Getting started
//!
//! The [`prelude`] module re-exports commonly used types and macros, allowing
//! the main parts of the ECS to be imported together.
//!
//! ```
//! use worldweft::prelude::*;
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

extern crate self as worldweft;

pub use self::component::Component;
pub use self::resource::{events::Event, Resource};
pub use worldweft_macros::{Component, Event, Resource};

pub(crate) mod helpers;

pub mod prelude;

pub mod app;

pub mod plugin;

pub mod world;

pub mod cell;

pub mod entity;

pub mod component;

pub mod resource;

pub mod system;

#[cfg(test)]
mod tests;
