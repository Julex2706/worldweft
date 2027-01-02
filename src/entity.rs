//! Entity identification and internal entity data.
//!
//! Provides [`Entity`], a lightweight identifier used to reference entities
//! within a [`World`](crate::world::World).
//!
//! Entity identifiers consist of an index and a generation. The generation
//! distinguishes different entity lifetimes that occupy the same index,
//! preventing identifiers belonging to despawned entities from becoming
//! valid again when their slots are reused.

/// A unique identifier for an entity within a world.
///
/// An entity identifier consists of an index and a generation. The index
/// identifies a slot in the world's entity storage, while the generation
/// distinguishes successive entities that occupy that same slot.
///
/// When an entity is despawned, its slot can be reused by another entity.
/// The new entity receives an incremented generation, ensuring that its
/// identifier differs from the identifier of the previous occupant.
///
/// `Entity` is `Copy`, so identifiers can be stored and passed around
/// without transferring ownership. It also implements `Eq`, `Hash`, and
/// `PartialEq`, allowing it to be compared and used as a key in hash maps
/// and sets.
///
/// An identifier alone does not guarantee that its entity is still alive.
/// Use [`World::is_alive`](crate::world::World::is_alive) to check whether
/// it currently refers to a living entity.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Entity {
    index: usize,
    generation: u32,
}

impl Entity {
    /// Creates an entity identifier from an index and generation.
    pub(crate) fn new(index: usize, generation: u32) -> Self {
        Self { index, generation }
    }

    /// Returns the entity's storage index.
    pub(crate) fn index(self) -> usize {
        self.index
    }

    /// Returns the entity's generation.
    pub(crate) fn generation(self) -> u32 {
        self.generation
    }
}

/// Internal data associated with an entity slot.
///
/// Stores the identifier currently assigned to the slot and whether that
/// slot represents a living entity.
///
/// This type is used internally by [`World`](crate::world::World) to track
/// entity lifetimes and validate entity identifiers. It is not intended
/// to be constructed or managed directly by application code.
pub struct EntityData {
    /// The identifier currently assigned to this slot.
    pub(crate) id: Entity,

    /// Whether this slot currently represents a living entity.
    pub(crate) alive: bool,
}

impl EntityData {
    /// Creates entity data for a living entity.
    pub(crate) fn new(id: Entity) -> Self {
        Self { id, alive: true }
    }
}
