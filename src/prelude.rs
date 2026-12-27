//! Convenient re-exports of the ECS's commonly used types and macros.
//!
//! The prelude provides a central place to import commonly used parts of
//! the ECS without having to import each type from its individual module.
//!
//! It includes:
//!
//! - Application management through [`App`] and [`Plugin`].
//! - Entity and component management through [`Entity`], [`Component`],
//!   [`ChildOf`], and [`Children`].
//! - Resource and event handling through [`Resource`], [`Events`],
//!   [`Event`], [`Exit`], [`Input`], and [`Time`].
//! - System parameters for accessing resources, querying entities,
//!   combining query data and filters, modifying entities, and spawning
//!   children. Combining query data with [`Or`] requires the `or_data`
//!   feature, which is disabled by default. [`Or`] and [`Xor`] can always
//!   be used to combine query filters.
//! - Macros for implementing the [`Component`], [`Resource`], and
//!   [`Event`] traits.
//!
//! **# Example**
//!
//! ```
//! use worldweft::prelude::*;
//! ```

// App, world and plugins
pub use crate::app::App;
pub use crate::plugin::Plugin;
pub use crate::world::World;

// Entities and components.
pub use crate::component::Component;
pub use crate::component::hierarchy::{ChildOf, Children};
pub use crate::entity::Entity;

// Resources.
pub use crate::resource::Resource;
pub use crate::resource::events::{Event, Events};
pub use crate::resource::exit::Exit;
pub use crate::resource::input::{Input, Key};
pub use crate::resource::time::Time;

// Systems and their parameters.
pub use crate::system::param::commands::{ChildBuilder, Commands, EntityCommands};
pub use crate::system::param::query::Query;
#[cfg(feature = "or_data")]
pub use crate::system::param::query::or::{Left, Right};
pub use crate::system::param::query::or::{Or, Xor};
pub use crate::system::param::query::filter::{With, Without};
pub use crate::system::param::res::{Res, ResMut};
pub use crate::system::param::single::Single;

// Macros
pub use crate::{make_component, make_event, make_resource};
