//! Event storage and handling.
//!
//! Provides the [`Event`] trait for marking event types and [`Events`] for
//! sending and reading typed events.
//!
//! Events are stored in separate queues for each event type. Sending an event
//! places it in a pending queue. When the queues advance, pending events
//! become readable and events from the previous readable queue are discarded.
//!
//! In an application update, event queues advance after all systems have run.
//! Consequently, events sent during one update become readable during the
//! following update and remain available to all systems until the next queue
//! advancement.
//!
//! Use `#[derive(Event)]` to implement the [`Event`] trait automatically.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use worldweft_macros::Resource;

/// A type that can be sent and received as an event.
///
/// Events represent values that can be communicated between systems or
/// application updates. Each event type has its own queue in [`Events`].
///
/// The trait is a marker trait and imposes no requirements beyond
/// `'static`. Use `#[derive(Event)]` to implement it automatically.
pub trait Event: 'static {}

/// Stores events of different types.
///
/// Each event type has an independent queue. Events are initially placed in
/// a pending queue and become readable when the queues advance.
///
/// Advancing the queues clears events from the previous readable queue and
/// moves pending events into it. Events therefore remain readable until the
/// next advancement.
///
/// The application advances event queues after executing all systems in an
/// update. Events sent during one update consequently become readable during
/// the next update.
///
/// The resource is created automatically when a [`World`](crate::world::World)
/// is initialized and can be accessed by systems through
/// [`Res`](crate::system::param::res::Res) or [`ResMut`](crate::system::param::res::ResMut).
#[derive(Resource)]
pub struct Events {
    /// Event queues indexed by their event type's [`TypeId`].
    ///
    /// Each queue stores pending and currently readable events.
    queues: HashMap<TypeId, Box<dyn ErasedQueue>>,
}

impl Events {
    /// Creates an empty event resource.
    pub fn new() -> Self {
        Self {
            queues: HashMap::new(),
        }
    }

    /// Sends an event to be made available after the next queue advancement.
    ///
    /// The event cannot be read until the next queue advancement.
    ///
    /// Multiple events of the same type can be sent before an advancement; they
    /// become readable together and retain their sending order.
    pub fn send<T: Event>(&mut self, event: T) {
        self.queues
            .entry(TypeId::of::<T>())
            .or_insert_with(|| {
                Box::new(EventQueue::<T> {
                    pending: Vec::new(),
                    readable: Vec::new(),
                })
            })
            .as_any_mut()
            .downcast_mut::<EventQueue<T>>()
            .expect("event queue has the wrong type")
            .pending
            .push(event);
    }

    /// Returns an iterator over currently readable events of the specified type.
    ///
    /// The iterator yields references to events in the order they were sent.
    /// Events in the pending queue are not included.
    ///
    /// If no events of the requested type are readable, the iterator is empty.
    pub fn read<T: Event>(&self) -> impl Iterator<Item = &T> {
        self.queues
            .get(&TypeId::of::<T>())
            .and_then(|q| q.as_any().downcast_ref::<EventQueue<T>>())
            .map(|q| q.readable.iter())
            .into_iter()
            .flatten()
    }

    /// Returns whether any events of the specified type are currently readable.
    ///
    /// Pending events are not considered readable until the next queue
    /// advancement.
    pub fn has<T: Event>(&self) -> bool {
        self.read::<T>().next().is_some()
    }

    /// Advances all event queues.
    ///
    /// Clears the previously readable events and moves pending events into
    /// the readable queues.
    pub(crate) fn advance(&mut self) {
        for queue in self.queues.values_mut() {
            queue.advance();
        }
    }
}

impl Default for Events {
    fn default() -> Self {
        Self::new()
    }
}

/// Stores pending and readable events of a single type.
struct EventQueue<T: Event> {
    /// Events waiting to become readable during the next queue advancement.
    pending: Vec<T>,
    /// Events currently available for reading.
    readable: Vec<T>,
}

/// Provides type-erased access to event queues.
trait ErasedQueue {
    /// Advances the queue, replacing its readable events with pending events.
    fn advance(&mut self);

    /// Returns this queue as `Any` for type-checked downcasting.
    fn as_any(&self) -> &dyn Any;

    /// Returns this queue as mutable `Any` for type-checked downcasting.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Event> ErasedQueue for EventQueue<T> {
    fn advance(&mut self) {
        self.readable.clear();
        std::mem::swap(&mut self.readable, &mut self.pending);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
