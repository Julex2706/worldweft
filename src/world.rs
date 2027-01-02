//! World storage and entity management.
//!
//! Provides [`World`], the central storage structure of an ECS application.
//! A world owns all entities, their components, and application-wide
//! resources.
//!
//! It provides operations for spawning and despawning entities, accessing
//! and modifying components and resources, and maintaining parent-child
//! relationships between entities.
//!
//! The world also coordinates deferred commands issued by systems and
//! advances event queues between application updates.
//!
//! A newly created world contains the built-in [`Time`], [`Input`],
//! [`Events`], and [`Exit`] resources.

use crate::cell::Slot;
use crate::component::Component;
use crate::component::hierarchy::{ChildOf, Children};
use crate::component::storage::{ComponentStorage, ErasedStorage};
use crate::entity::{Entity, EntityData};
use crate::resource::Resource;
use crate::resource::events::Events;
use crate::resource::exit::Exit;
use crate::resource::input::Input;
use crate::resource::time::Time;
use crate::system::param::commands::{Deferred, EntityCommands};
use std::any::{Any, TypeId};
use std::cell::{Ref, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The central storage and management structure of an ECS application.
///
/// A world owns all entities, their components, and the resources available
/// to systems. It provides the operations for creating and destroying
/// entities, accessing and modifying their components, managing resources,
/// and maintaining entity hierarchies.
///
/// Entities are identified by [`Entity`] values. Components are stored
/// separately by type and associated with individual entities, while
/// resources are stored independently of entities and are identified by
/// their type.
///
/// A world also manages deferred commands issued by systems and advances
/// event queues between application updates.
///
/// A newly created world contains the built-in [`Time`], [`Input`],
/// [`Events`], and [`Exit`] resources.
pub struct World {
    /// Entity slots indexed by each entity's index.
    ///
    /// Slots remain allocated after despawning and can be reused with a
    /// new generation.
    entities: Vec<EntityData>,

    /// Type-erased component storages, indexed by component type.
    components: HashMap<TypeId, Box<dyn ErasedStorage>>,

    /// Type-erased resources, indexed by resource type.
    resources: HashMap<TypeId, Box<dyn Any>>,

    /// Shared queue of deferred commands issued through system parameters.
    pub(crate) deferred: Rc<RefCell<Deferred>>,
}

impl World {
    // --- Construction ---

    /// Creates an empty world with the built-in [`Time`], [`Input`], [`Events`],
    /// and [`Exit`] resources initialized.
    pub fn new() -> Self {
        let mut world = Self {
            entities: Vec::new(),
            components: HashMap::new(),
            resources: HashMap::new(),
            deferred: Rc::default(),
        };
        world.insert_resource(Time::new());
        world.insert_resource(Input::new());
        world.insert_resource(Events::new());
        world.insert_resource(Exit::new());
        world
    }

    // --- Spawning ---

    /// Spawns a new entity.
    ///
    /// The entity is created immediately and is initially empty, with no
    /// components attached to it.
    ///
    /// Returns an [`EntityCommands`] value for configuring the newly spawned
    /// entity. Operations performed through this value are applied immediately
    /// because the entity was spawned directly through the world.
    pub fn spawn(&mut self) -> EntityCommands<'_> {
        let id = self.deferred.borrow_mut().reserve();
        self.materialize(id);
        EntityCommands::new(self, id)
    }

    /// Spawns a child entity under an existing parent.
    ///
    /// The child is materialized immediately and receives a `ChildOf` component.
    /// The parent's `Children` component is updated accordingly.
    ///
    /// Panics if the parent is not alive.
    pub(crate) fn spawn_child(&mut self, parent: Entity) -> EntityCommands<'_> {
        assert!(
            self.is_alive(parent),
            "cannot spawn a child of despawned entity {parent:?}",
        );
        let child = self.deferred.borrow_mut().reserve();
        self.spawn_child_at(parent, child);
        EntityCommands::new(self, child)
    }

    /// Materializes a child entity and attaches it to its parent.
    ///
    /// If the parent is no longer alive, the newly materialized child is
    /// immediately despawned instead.
    pub(crate) fn spawn_child_at(&mut self, parent: Entity, child: Entity) {
        self.materialize(child);
        if !self.is_alive(parent) {
            self.despawn(child);
            return;
        }
        self.raw_insert(child, ChildOf { parent });
        self.push_child(parent, child);
    }

    /// Materializes a reserved entity identifier in the world's entity storage.
    ///
    /// Extends the entity slot vector with dead placeholders when necessary,
    /// then marks the identifier's slot as alive.
    pub(crate) fn materialize(&mut self, entity: Entity) {
        while self.entities.len() <= entity.index() {
            let index = self.entities.len();
            let mut placeholder = EntityData::new(Entity::new(index, 0));
            placeholder.alive = false;
            self.entities.push(placeholder);
        }
        let slot = &mut self.entities[entity.index()];
        slot.id = entity;
        slot.alive = true;
    }

    // --- Entity queries ---

    /// Returns whether the specified entity is currently alive.
    ///
    /// An entity is considered alive only if its identifier matches the
    /// identifier currently occupying its slot in the world. This also checks
    /// the entity's generation, so an identifier belonging to a previously
    /// despawned entity does not become valid again when its slot is reused.
    ///
    /// Returns `false` if the entity has never existed, has been despawned,
    /// or its slot has since been reused by another entity.
    pub fn is_alive(&self, entity: Entity) -> bool {
        self.entities
            .get(entity.index())
            .is_some_and(|data| data.alive && data.id == entity)
    }

    /// Returns the number of currently alive entities.
    ///
    /// Despawned entities are not included in the count, even if their slots
    /// remain allocated internally.
    pub fn entity_count(&self) -> usize {
        self.entities.iter().filter(|data| data.alive).count()
    }

    /// Returns the slot index of an alive entity.
    ///
    /// Returns `None` if the entity identifier is not currently valid.
    pub(crate) fn slot_of(&self, entity: Entity) -> Option<usize> {
        self.is_alive(entity).then_some(entity.index())
    }

    /// Returns the entity slot storage, including dead and placeholder slots.
    ///
    /// The returned slice is indexed by entity index.
    pub(crate) fn entity_slots(&self) -> &[EntityData] {
        &self.entities
    }

    // --- Despawning ---

    /// Despawns an entity and detaches it from its hierarchy.
    ///
    /// The entity is removed from the world, along with all of its components.
    /// If it has a parent, it is removed from that parent's [`Children`]
    /// component. Any children it has are left alive but lose their
    /// [`ChildOf`] components.
    ///
    /// The entity's slot can be reused by a subsequently spawned entity, but
    /// the new entity receives a different generation.
    ///
    /// Returns `true` if the entity was alive and successfully despawned,
    /// or `false` if it was already despawned or never existed.
    pub fn despawn(&mut self, entity: Entity) -> bool {
        if !self.is_alive(entity) {
            return false;
        }
        self.detach_from_parent(entity);
        self.orphan_children(entity);
        self.free_slot(entity);
        true
    }

    /// Despawns an entity and all of its descendants.
    ///
    /// The entity and every entity reachable through its [`Children`]
    /// components are removed from the world, along with all their components.
    /// The despawned root entity is also detached from its own parent, if it
    /// has one.
    ///
    /// Unlike [`World::despawn`], this method does not leave descendants alive.
    /// It removes the entire descendant hierarchy.
    ///
    /// Returns `true` if the specified entity was alive and successfully
    /// despawned along with its descendants, or `false` if it was already
    /// despawned or never existed.
    pub fn despawn_recursive(&mut self, entity: Entity) -> bool {
        if !self.is_alive(entity) {
            return false;
        }
        self.detach_from_parent(entity);
        let mut stack = vec![entity];
        let mut doomed = Vec::new();
        while let Some(current) = stack.pop() {
            stack.extend(self.children_of(current));
            doomed.push(current);
        }
        for e in doomed {
            self.free_slot(e);
        }
        true
    }

    /// Removes an entity's components and releases its slot for reuse.
    ///
    /// Advances the slot's generation before returning the new identifier to
    /// the deferred entity allocator. If the generation cannot be incremented,
    /// the slot is permanently retired and cannot be reused.
    fn free_slot(&mut self, entity: Entity) {
        let Some(generation) = entity.generation().checked_add(1) else {
            for storage in self.components.values_mut() {
                storage.remove_slot(entity.index())
            }

            self.entities[entity.index()].alive = false;
            return
        };

        let next = Entity::new(entity.index(), generation);

        for storage in self.components.values_mut() {
            storage.remove_slot(entity.index());
        }

        let slot = &mut self.entities[entity.index()];
        slot.alive = false;
        slot.id = next;

        self.deferred.borrow_mut().release(next);
    }

    // --- Components ---

    /// Returns an immutable reference to an entity's component, if present.
    ///
    /// The component is identified by its type. Returns `None` if the entity
    /// is not alive or does not have a component of the requested type.
    ///
    /// The returned [`Ref`] provides shared access to the component and keeps
    /// its storage borrow active for as long as the reference is held.
    pub fn get_component<T: Component>(&self, entity: Entity) -> Option<Ref<'_, T>> {
        let slot = self.slot_of(entity)?;
        self.storage()?.cell(slot).map(Slot::borrow)
    }

    /// Returns a mutable reference to an entity's component, if present.
    ///
    /// The component is identified by its type. Returns `None` if the entity
    /// is not alive or does not have a component of the requested type.
    ///
    /// Mutable access requires exclusive access to the world.
    pub fn get_component_mut<T: Component>(&mut self, entity: Entity) -> Option<&mut T> {
        if !self.is_alive(entity) {
            return None;
        }
        self.raw_get_mut(entity)
    }

    /// Inserts a component into an entity.
    ///
    /// If the entity already has a component of the same type, the existing
    /// component is replaced by the supplied value.
    ///
    /// Inserting a [`ChildOf`] component establishes a parent-child
    /// relationship. The entity is detached from its previous parent, if any,
    /// and added to the new parent's [`Children`] component.
    ///
    /// Inserting a [`Children`] component replaces the entity's existing
    /// child relationships. Its previous children are left alive but lose
    /// their [`ChildOf`] components. Each newly listed child is detached
    /// from its previous parent, if necessary, and receives a [`ChildOf`]
    /// component pointing to the entity.
    ///
    /// Hierarchy relationships are validated before they are modified. Parents
    /// and children must be alive, an entity cannot be its own parent, child
    /// lists cannot contain duplicates, and relationships must not create
    /// cycles.
    ///
    /// # Panics
    ///
    /// Panics if the entity is not alive, or if inserting a hierarchy component
    /// would violate any of the hierarchy constraints.
    pub fn insert_component<T: Component>(&mut self, entity: Entity, value: T) {
        assert!(
            self.is_alive(entity),
            "cannot insert a component on despawned entity {entity:?}"
        );

        let type_id = TypeId::of::<T>();

        if type_id == TypeId::of::<ChildOf>() {
            let child = *(&value as &dyn Any).downcast_ref::<ChildOf>().unwrap();

            assert!(
                self.is_alive(child.parent),
                "cannot parent an entity to despawned entity {:?}",
                child.parent
            );
            assert_ne!(entity, child.parent, "an entity cannot parent itself");

            let mut current = Some(child.parent);
            while let Some(ancestor) = current {
                assert_ne!(ancestor, entity, "hierarchy cycle detected");
                current = self.parent_of(ancestor);
            }

            self.detach_from_parent(entity);
            self.raw_insert(entity, value);
            self.push_child(child.parent, entity);
            return;
        } else if type_id == TypeId::of::<Children>() {
            let parent = (&value as &dyn Any)
                .downcast_ref::<Children>()
                .unwrap()
                .children
                .clone();

            let mut seen = HashSet::new();

            for &child in &parent {
                assert!(
                    self.is_alive(child),
                    "cannot add despawned entity {child:?} as a child"
                );
                assert!(
                    seen.insert(child),
                    "cannot add duplicate child entity {child:?}"
                );
                assert_ne!(entity, child, "an entity cannot parent itself");

                let mut current = Some(entity);
                while let Some(ancestor) = current {
                    assert_ne!(ancestor, child, "hierarchy cycle detected");
                    current = self.parent_of(ancestor);
                }
            }

            self.orphan_children(entity);

            for child in parent {
                self.detach_from_parent(child);
                self.raw_insert(child, ChildOf { parent: entity });
            }

            self.raw_insert(entity, value);
            return;
        }

        self.raw_insert(entity, value);
    }

    /// Removes a component from an entity.
    ///
    /// The component is identified by its type. If the entity does not have
    /// a component of that type, nothing is changed.
    ///
    /// Removing a [`ChildOf`] component also removes the entity from its
    /// parent's [`Children`] component. If the parent has no remaining
    /// children, its [`Children`] component is removed as well.
    ///
    /// Removing a [`Children`] component removes the corresponding [`ChildOf`]
    /// components from all the entity's children. Those children remain
    /// alive but are no longer attached to this parent.
    ///
    /// Returns `true` if the component was present and removed, or `false`
    /// if it was not present.
    ///
    /// # Panics
    ///
    /// Panics if the entity is not alive.
    pub fn remove_component<T: Component>(&mut self, entity: Entity) -> bool {
        assert!(
            self.is_alive(entity),
            "cannot remove a component from despawned entity {entity:?}"
        );
        let type_id = TypeId::of::<T>();
        if type_id == TypeId::of::<ChildOf>() {
            let had = self.raw_has::<ChildOf>(entity);
            self.detach_from_parent(entity);
            return had;
        } else if type_id == TypeId::of::<Children>() {
            let had = self.raw_has::<Children>(entity);
            self.orphan_children(entity);
            return had;
        }
        self.raw_remove::<T>(entity)
    }

    // --- Component storages ---

    /// Returns the storage for a component type, if it has been created.
    pub(crate) fn storage<T: Component>(&self) -> Option<&ComponentStorage<T>> {
        self.components
            .get(&TypeId::of::<T>())?
            .as_any()
            .downcast_ref()
    }

    /// Returns mutable access to an existing component storage, if present.
    fn storage_mut<T: Component>(&mut self) -> Option<&mut ComponentStorage<T>> {
        self.components
            .get_mut(&TypeId::of::<T>())?
            .as_any_mut()
            .downcast_mut()
    }

    /// Returns mutable access to a component storage, creating it if necessary.
    ///
    /// The storage is indexed by entity slot and is initially empty.
    fn storage_or_create<T: Component>(&mut self) -> &mut ComponentStorage<T> {
        self.components
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(ComponentStorage::<T>::new()))
            .as_any_mut()
            .downcast_mut()
            .expect("component storage has the wrong type")
    }

    /// Inserts a component into its type-specific storage.
    ///
    /// Assumes the entity has already been validated by the caller.
    fn raw_insert<T: Component>(&mut self, entity: Entity, value: T) {
        self.storage_or_create().insert(entity.index(), value);
    }

    /// Removes a component from its type-specific storage.
    ///
    /// Returns `true` if the component was present and removed.
    fn raw_remove<T: Component>(&mut self, entity: Entity) -> bool {
        self.storage_mut::<T>()
            .is_some_and(|storage| storage.remove(entity.index()))
    }

    /// Returns mutable access to a component in its type-specific storage.
    ///
    /// Returns `None` if the storage or component does not exist.
    fn raw_get_mut<T: Component>(&mut self, entity: Entity) -> Option<&mut T> {
        self.storage_mut()?.get_mut(entity.index())
    }

    /// Returns whether an entity's slot contains a component of the specified type.
    fn raw_has<T: Component>(&self, entity: Entity) -> bool {
        self.storage::<T>()
            .is_some_and(|storage| storage.contains(entity.index()))
    }

    // --- Hierarchy helpers ---

    /// Returns the parent recorded by an entity's `ChildOf` component, if any.
    fn parent_of(&self, entity: Entity) -> Option<Entity> {
        self.storage::<ChildOf>()?
            .cell(entity.index())
            .map(|parent| parent.borrow().parent)
    }

    /// Returns the children recorded by an entity's `Children` component.
    ///
    /// Returns an empty vector if the component is absent.
    fn children_of(&self, entity: Entity) -> Vec<Entity> {
        self.storage::<Children>()
            .and_then(|storage| storage.cell(entity.index()))
            .map(|children| children.borrow().children.clone())
            .unwrap_or_default()
    }

    /// Adds a child to a parent's `Children` component.
    ///
    /// Creates the component if the parent does not already have one.
    fn push_child(&mut self, parent: Entity, child: Entity) {
        match self.raw_get_mut::<Children>(parent) {
            Some(children) => children.children.push(child),
            None => self.raw_insert(
                parent,
                Children {
                    children: vec![child],
                },
            ),
        }
    }

    /// Detaches an entity from its current parent.
    ///
    /// Removes the entity's `ChildOf` component and removes it from the
    /// parent's `Children` component. The parent's `Children` component is
    /// also removed if it becomes empty.
    fn detach_from_parent(&mut self, entity: Entity) {
        let Some(parent) = self.parent_of(entity) else {
            return;
        };
        self.raw_remove::<ChildOf>(entity);
        if !self.is_alive(parent) {
            return;
        }
        let now_empty = match self.raw_get_mut::<Children>(parent) {
            Some(children) => {
                children.children.retain(|&c| c != entity);
                children.children.is_empty()
            }
            None => false,
        };
        if now_empty {
            self.raw_remove::<Children>(parent);
        }
    }

    /// Detaches all children from an entity.
    ///
    /// Removes the `ChildOf` component from each child that is still alive,
    /// then removes the entity's `Children` component. The children themselves
    /// remain alive.
    fn orphan_children(&mut self, entity: Entity) {
        for child in self.children_of(entity) {
            if self.is_alive(child) {
                self.raw_remove::<ChildOf>(child);
            }
        }
        self.raw_remove::<Children>(entity);
    }

    // --- Resources ---

    /// Returns whether a resource of the specified type exists in the world.
    ///
    /// Resources are identified by their concrete type, so each resource type
    /// can have at most one stored value in a world.
    pub fn has_resource<T: Resource>(&self) -> bool {
        self.resources.contains_key(&TypeId::of::<T>())
    }

    /// Returns an immutable reference to a resource, if present.
    ///
    /// The resource is identified by its type. Returns `None` if the world
    /// does not contain a resource of the requested type.
    ///
    /// The returned [`Ref`] provides shared access to the resource and keeps
    /// its storage borrow active for as long as the reference is held.
    pub fn get_resource<T: Resource>(&self) -> Option<Ref<'_, T>> {
        self.resource_slot().map(Slot::borrow)
    }

    /// Returns a mutable reference to a resource, if present.
    ///
    /// The resource is identified by its type. Returns `None` if the world
    /// does not contain a resource of the requested type.
    ///
    /// Mutable access requires exclusive access to the world.
    pub fn get_resource_mut<T: Resource>(&mut self) -> Option<&mut T> {
        self.resources
            .get_mut(&TypeId::of::<T>())?
            .downcast_mut()
            .map(Slot::get_mut)
    }

    /// Returns the typed storage slot for a resource, if present.
    ///
    /// The slot provides interior mutability for shared resource access.
    pub(crate) fn resource_slot<T: Resource>(&self) -> Option<&Slot<T>> {
        self.resources.get(&TypeId::of::<T>())?.downcast_ref()
    }

    /// Inserts a resource into the world.
    ///
    /// Resources are identified by their concrete type. If a resource of the
    /// same type already exists, it is replaced by the supplied value.
    pub fn insert_resource<T: Resource>(&mut self, value: T) {
        self.resources
            .insert(TypeId::of::<T>(), Box::new(Slot::new(value)));
    }

    /// Removes a resource from the world and returns its value, if present.
    ///
    /// The resource is identified by its type. If the world does not contain
    /// a resource of the requested type, returns `None`.
    ///
    /// Removing a resource does not affect entities or components that may
    /// depend on it.
    pub fn remove_resource<T: Resource>(&mut self) -> Option<T> {
        let boxed = self.resources.remove(&TypeId::of::<T>())?;
        boxed
            .downcast::<Slot<T>>()
            .ok()
            .map(|slot| (*slot).into_inner())
    }

    // --- Exit ---

    /// Requests that the application exits.
    ///
    /// Sets the request flag on the world's [`Exit`] resource. If the resource
    /// does not currently exist, it is created and initialized with the request
    /// already set.
    ///
    /// The request is observed by the application's execution loop, which
    /// stops running after detecting it.
    pub fn request_exit(&mut self) {
        if let Some(exit) = self.get_resource_mut::<Exit>() {
            exit.request();
            return;
        }
        let mut exit = Exit::new();
        exit.request();
        self.insert_resource(exit);
    }

    /// Returns whether an application exit has been requested.
    ///
    /// Returns `true` if the world's [`Exit`] resource exists and its request
    /// flag is set. Returns `false` if the resource is absent or no exit has
    /// been requested.
    pub fn exit_requested(&self) -> bool {
        self.get_resource::<Exit>()
            .is_some_and(|exit| exit.requested())
    }

    // --- End of frame ---

    /// Updates the built-in [`Time`] resource.
    ///
    /// Measures the actual time elapsed since the previous update and advances
    /// the accumulated elapsed duration.
    ///
    /// Does nothing if the world does not contain a [`Time`] resource.
    pub fn update_time(&mut self) {
        if let Some(time) = self.get_resource_mut::<Time>() {
            time.update();
        }
    }

    /// Applies all commands currently waiting in the deferred command queue.
    ///
    /// Deferred commands are executed in the order they were queued. The queue
    /// is cleared before execution, so commands queued while applying the current
    /// batch are left for a subsequent call.
    ///
    /// This method is called automatically by [`App`](crate::app::App) after its
    /// systems have executed. When managing a [`World`] directly, call it explicitly
    /// to apply deferred changes.
    pub fn apply_commands(&mut self) {
        let commands = self.deferred.borrow_mut().take();
        for command in commands {
            command(self);
        }
    }

    /// Advances the world's event queues to the next frame.
    ///
    /// Events sent during the previous frame become readable, while events that
    /// were already readable are discarded. All systems within a frame should
    /// have an opportunity to read the current events before this method is called.
    ///
    /// This method is called automatically by [`App`](crate::app::App) after its
    /// systems have executed and deferred commands have been applied.
    /// When managing a [`World`] directly, call it once per frame after processing
    /// the current events.
    ///
    /// Does nothing if the [`Events`] resource is absent.
    pub fn advance_events(&mut self) {
        if let Some(events) = self.get_resource_mut::<Events>() {
            events.advance();
        }
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}