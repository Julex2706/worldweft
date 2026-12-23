//! System parameters for accessing ECS data.
//!
//! Provides the parameter types that systems can use to access resources,
//! query components, inspect individual entities, and issue deferred
//! world commands.
//!
//! System parameters determine what data a system can access and whether
//! that access is shared or mutable. Their access requirements are collected
//! when a system is converted through [`IntoSystem`](super::IntoSystem)
//! and checked for conflicts.
//!
//! The available parameter types are organized into the following modules:
//!
//! - [`res`] provides parameters for accessing resources.
//! - [`query`] provides parameters for querying entities and their components.
//! - [`single`] provides a parameter for accessing exactly one matching entity.
//! - [`commands`] provides parameters for issuing deferred world commands.

use std::rc::Rc;
use crate::system::access::SystemAccess;
use crate::world::World;

pub(super) trait SystemParam {
    fn access(access: &mut SystemAccess);
    fn get_param(world: &Rc<World>) -> Self;
}

pub mod res;

pub mod query;

pub mod single;

pub mod commands;