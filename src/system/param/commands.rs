//! Deferred commands for modifying the world.
//!
//! Provides [`Commands`] for issuing deferred world operations from systems,
//! [`EntityCommands`] for configuring individual entities, and
//! [`ChildBuilder`] for spawning child entities.
//!
//! Commands obtained through a system are queued and applied after all
//! systems have executed. This allows systems to request world modifications
//! without applying them while other systems are still running.
//!
//! Commands obtained directly from the world operate immediately instead.
//! Both execution modes use the same entity and component operations,
//! including the maintenance of parent-child relationships.
//!
//! Entities spawned through deferred commands are assigned identifiers
//! immediately, but are not materialized in the world until the queued
//! commands are applied.
//!
//! Resource insertions and removals are deferred in the same way. Primitive
//! resources cannot be inserted or removed through deferred commands.

use crate::component::Component;
use crate::entity::Entity;
use crate::resource::{Resource, events::Events, exit::Exit, input::Input, time::Time};
use crate::system::{
    access::SystemAccess,
    param::{SystemParam, SystemParamInternal, private::Sealed},
};
use crate::world::World;
use std::any::TypeId;
use std::cell::RefCell;
use std::rc::Rc;

const PRIMITIVE_TYPES: [TypeId; 4] = [
    TypeId::of::<Time>(),
    TypeId::of::<Input>(),
    TypeId::of::<Events>(),
    TypeId::of::<Exit>(),
];

/// Provides deferred commands for modifying the world from a system.
///
/// Commands issued through this parameter are queued and applied after all
/// systems have executed during an application update.
///
/// Unlike [`EntityCommands`] obtained directly from a [`World`], operations
/// issued through `Commands` are not applied immediately. Entities spawned
/// through this parameter are reserved immediately, however, so their
/// identifiers can be used by subsequent deferred commands before they are
/// materialized in the world.
pub struct Commands {
    shared: Rc<RefCell<Deferred>>,
}

impl Commands {
    pub(crate) fn new(world: &World) -> Self {
        Self {
            shared: world.deferred.clone(),
        }
    }

    /// Reserves a new entity and returns commands for configuring it.
    ///
    /// The entity receives an identifier immediately, but is not materialized
    /// in the world until deferred commands are applied.
    ///
    /// Returns [`EntityCommands`] targeting the reserved entity.
    pub fn spawn(&mut self) -> EntityCommands<'static> {
        let entity = self
            .shared
            .borrow_mut()
            .spawn(|world, id| world.materialize(id));
        self.entity(entity)
    }

    /// Returns commands for modifying an existing entity.
    ///
    /// Operations issued through the returned commands are deferred until
    /// the queued commands are applied.
    ///
    /// If the entity is no longer alive when an operation is executed, that
    /// operation is skipped.
    ///
    /// The entity is not checked for existence when this method is called.
    pub fn entity(&mut self, entity: Entity) -> EntityCommands<'static> {
        EntityCommands {
            target: Target::Deferred(self.shared.clone()),
            entity,
        }
    }

    /// Inserts a resource into the world.
    ///
    /// If a resource of the same type is already present, it is replaced.
    ///
    /// Inserting a primitive resource is ignored.
    ///
    /// The operation is deferred until all systems have executed during
    /// the application update.
    ///
    /// Returns `self` to allow chaining further commands.
    pub fn insert_resource<T: Resource>(&mut self, value: T) -> &mut Self {
        if PRIMITIVE_TYPES.contains(&TypeId::of::<T>()) {
            return self;
        }

        self.shared.borrow_mut().push(move |world| {
            world.insert_resource(value);
        });
        self
    }

    /// Removes a resource of the specified type from the world.
    ///
    /// If the resource is not present, nothing is changed.
    ///
    /// Removing a primitive resource is ignored.
    ///
    /// The operation is deferred until all systems have executed during
    /// the application update.
    ///
    /// Returns `self` to allow chaining further commands.
    pub fn remove_resource<T: Resource>(&mut self) -> &mut Self {
        if PRIMITIVE_TYPES.contains(&TypeId::of::<T>()) {
            return self;
        }

        self.shared.borrow_mut().push(move |world| {
            world.remove_resource::<T>();
        });
        self
    }
}

impl Sealed for Commands {}
impl SystemParam for Commands {}
impl SystemParamInternal for Commands {
    fn access(_: &mut SystemAccess) {}

    fn get_param(world: &Rc<World>) -> Self {
        Commands::new(world)
    }
}

/// Provides commands for modifying a specific entity.
///
/// Commands can be obtained immediately through [`World::spawn`] or
/// deferred through [`Commands`] and [`ChildBuilder`].
///
/// Operations are applied immediately when the commands target a mutable
/// world reference, and deferred when they target a command queue.
///
/// Methods that modify the entity return `Self` where applicable, allowing
/// multiple operations to be chained.
pub struct EntityCommands<'w> {
    target: Target<'w>,
    entity: Entity,
}

impl<'w> EntityCommands<'w> {
    pub(crate) fn new(world: &'w mut World, entity: Entity) -> Self {
        Self {
            target: Target::Immediate(world),
            entity,
        }
    }

    /// Returns the identifier of the target entity.
    ///
    /// The identifier can be used to refer to the entity in other world
    /// operations or deferred commands.
    pub fn id(&self) -> Entity {
        self.entity
    }

    /// Inserts a component into the target entity.
    ///
    /// If a component of the same type is already present, it is replaced.
    ///
    /// Inserting [`ChildOf`](crate::component::hierarchy::ChildOf) automatically
    /// updates the corresponding [`Children`](crate::component::hierarchy::Children)
    /// component on the parent. Inserting `Children` updates the corresponding
    /// `ChildOf` components on the listed children. Invalid hierarchy
    /// relationships are rejected.
    ///
    /// The operation is applied immediately or deferred, depending on how
    /// these commands were obtained.
    ///
    /// Returns `self` to allow chaining further commands.
    pub fn insert<T: Component>(mut self, value: T) -> Self {
        self.run(move |world, entity| world.insert_component(entity, value));
        self
    }

    /// Removes a component of the specified type from the target entity.
    ///
    /// If the component is not present, nothing is changed.
    ///
    /// Removing [`ChildOf`](crate::component::hierarchy::ChildOf) also removes
    /// the entity from its parent's
    /// [`Children`](crate::component::hierarchy::Children) component. Removing
    /// `Children` removes the corresponding `ChildOf` components from its
    /// children, leaving them without a parent.
    ///
    /// The operation is applied immediately or deferred, depending on how
    /// these commands were obtained.
    ///
    /// Returns `self` to allow chaining further commands.
    pub fn remove<T: Component>(mut self) -> Self {
        self.run(|world, entity| {
            world.remove_component::<T>(entity);
        });
        self
    }

    /// Provides access to a builder for spawning child entities.
    ///
    /// The supplied closure is executed immediately to configure the builder.
    /// Child entities spawned through it are linked to the target entity.
    ///
    /// Child spawning and subsequent entity modifications use the same
    /// immediate or deferred execution mode as these commands.
    ///
    /// Returns `self` to allow chaining further commands.
    pub fn with_children(mut self, f: impl FnOnce(&mut ChildBuilder)) -> Self {
        f(&mut ChildBuilder {
            target: self.target.reborrow(),
            parent: self.entity,
        });
        self
    }

    /// Despawns the target entity.
    ///
    /// The entity is removed from the world, and any children are left without
    /// a parent.
    ///
    /// The operation is applied immediately or deferred, depending on how
    /// these commands were obtained.
    pub fn despawn(mut self) {
        self.run(|world, entity| {
            world.despawn(entity);
        });
    }

    /// Recursively despawns the target entity and all its descendants.
    ///
    /// The entire descendant hierarchy is removed from the world.
    ///
    /// The operation is applied immediately or deferred, depending on how
    /// these commands were obtained.
    pub fn despawn_recursive(mut self) {
        self.run(|world, entity| {
            world.despawn_recursive(entity);
        });
    }

    fn run(&mut self, f: impl FnOnce(&mut World, Entity) + 'static) {
        let entity = self.entity;
        match &mut self.target {
            Target::Immediate(world) => f(world, entity),
            Target::Deferred(shared) => shared.borrow_mut().push(move |world| {
                if world.is_alive(entity) {
                    f(world, entity);
                }
            }),
        }
    }
}

/// Provides a builder for spawning child entities.
///
/// Each entity spawned through this builder is automatically linked to
/// the builder's parent.
///
/// Child spawning uses the same immediate or deferred execution mode as
/// the commands from which the builder was obtained.
pub struct ChildBuilder<'w> {
    target: Target<'w>,
    parent: Entity,
}

impl ChildBuilder<'_> {
    /// Spawns a child entity and returns commands for configuring it.
    ///
    /// The new entity is linked to the builder's parent when it is spawned.
    /// Its identifier is available immediately, even when the operation is
    /// deferred.
    ///
    /// Returns [`EntityCommands`] targeting the new child entity.
    pub fn spawn(&mut self) -> EntityCommands<'_> {
        let parent = self.parent;
        match &mut self.target {
            Target::Immediate(world) => world.spawn_child(parent),
            Target::Deferred(shared) => {
                let entity = shared
                    .borrow_mut()
                    .spawn(move |world, id| world.spawn_child_at(parent, id));
                EntityCommands {
                    target: Target::Deferred(shared.clone()),
                    entity,
                }
            }
        }
    }
}

// --- Internals ---

enum Target<'w> {
    Immediate(&'w mut World),
    Deferred(Rc<RefCell<Deferred>>),
}

impl Target<'_> {
    fn reborrow(&mut self) -> Target<'_> {
        match self {
            Target::Immediate(world) => Target::Immediate(world),
            Target::Deferred(shared) => Target::Deferred(shared.clone()),
        }
    }
}

type Command = Box<dyn FnOnce(&mut World)>;

#[derive(Default)]
pub(crate) struct Deferred {
    free: Vec<Entity>,
    next_index: usize,
    commands: Vec<Command>,
}

impl Deferred {
    pub(crate) fn reserve(&mut self) -> Entity {
        self.free.pop().unwrap_or_else(|| {
            let entity = Entity::new(self.next_index, 0);
            self.next_index += 1;
            entity
        })
    }

    pub(crate) fn release(&mut self, entity: Entity) {
        self.free.push(entity);
    }

    fn spawn(&mut self, f: impl FnOnce(&mut World, Entity) + 'static) -> Entity {
        let entity = self.reserve();
        self.push(move |world| f(world, entity));
        entity
    }

    fn push(&mut self, command: impl FnOnce(&mut World) + 'static) {
        self.commands.push(Box::new(command));
    }

    pub(crate) fn take(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }
}
