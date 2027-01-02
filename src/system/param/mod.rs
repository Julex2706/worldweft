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

use crate::system::access::SystemAccess;
use crate::world::World;
use std::rc::Rc;

/// A parameter type that provides a system with access to ECS data.
///
/// Implementations define the access requirements of the parameter and
/// how it is retrieved from the [`World`] when the system runs.
///
/// The access requirements are used to detect conflicts between systems
/// and ensure that their data access is compatible.
pub trait SystemParam: SystemParamInternal {}

use internal::*;
pub(crate) mod internal {
    use super::*;

    /// Internal interface for registering and retrieving system parameters.
    ///
    /// Implementations declare their world access requirements and provide
    /// the parameter value when a system executes.
    pub trait SystemParamInternal {
        /// Registers this parameter's access requirements.
        ///
        /// The requirements are later checked for conflicts during system
        /// conversion.
        fn access(access: &mut SystemAccess);

        /// Retrieves this parameter from the world.
        fn get_param(world: &Rc<World>) -> Self;
    }
}

pub mod res;

pub mod query;

pub mod single;

pub mod commands;
