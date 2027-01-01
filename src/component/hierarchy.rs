//! Components for representing entity hierarchies.
//!
//! Provides [`ChildOf`] and [`Children`], which represent parent-child
//! relationships between entities.
//!
//! [`ChildOf`] identifies an entity's parent, while [`Children`] stores the
//! entities that have a particular entity as their parent. Together, they
//! represent both sides of each parent-child relationship.
//!
//! The [`World`](crate::world::World) maintains these components when
//! relationships are modified through its component and entity management
//! operations. This includes keeping both sides synchronized when entities
//! are reparented, when hierarchy components are removed, and when entities
//! are despawned.
//!
//! Directly modifying the public fields of these components bypasses the
//! world's hierarchy management and can leave the relationships inconsistent.

use worldweft_macros::Component;
use crate::entity::Entity;

/// Identifies the parent of an entity.
///
/// Each entity can have at most one parent. The parent-child relationship is
/// represented on both entities: the child stores a `ChildOf` component, and
/// the parent stores a [`Children`] component containing the child.
///
/// The [`World`](crate::world::World) keeps these components synchronized
/// when hierarchy relationships are modified through its component and
/// entity management operations.
///
/// Directly modifying [`parent`](Self::parent) bypasses this synchronization.
#[derive(Debug, Copy, Clone, Component)]
pub struct ChildOf {
    /// The entity's parent.
    ///
    /// This entity must be alive and cannot be the entity that owns this
    /// `ChildOf` component. The world also prevents relationships that would
    /// create a cycle in the hierarchy.
    pub(crate) parent: Entity,
}
impl ChildOf {
    /// Creates a parent-child relationship with the given parent.
    pub fn new(parent: Entity) -> Self {
        Self { parent }
    }

    /// Returns the entity's parent.
    pub fn parent(&self) -> Entity {
        self.parent
    }
}

/// Identifies the children of an entity.
///
/// Stores the entities that have this entity as their parent. Each listed
/// child has a corresponding [`ChildOf`] component referring back to this
/// entity.
///
/// The [`World`](crate::world::World) keeps these components synchronized
/// when hierarchy relationships are modified through its component and
/// entity management operations.
///
/// Directly modifying [`children`](Self::children) bypasses this
/// synchronization.
#[derive(Debug, Clone, Component)]
pub struct Children {
    /// The entities that are children of this entity.
    ///
    /// Each entity must be alive, must be distinct, and cannot be the entity
    /// that owns this `Children` component. The world also prevents
    /// relationships that would create a cycle in the hierarchy.
    pub(crate) children: Vec<Entity>,
}
impl Children {
    /// Creates a collection of child entities.
    pub fn new(children: &[Entity]) -> Self {
        Self {
            children: children.to_vec(),
        }
    }

    /// Returns the entities that are children of this entity.
    pub fn children(&self) -> &[Entity] {
        &self.children
    }
}