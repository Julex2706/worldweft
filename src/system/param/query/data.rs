//! Query data traits and implementations.
//!
//! Defines the traits used to describe query data, its access requirements,
//! and how component values are retrieved from a world.

use crate::cell::{Exclusive, Shared, Slot};
use crate::component::Component;
use crate::component::storage::ComponentStorage;
use crate::entity::{Entity, EntityData};
use crate::helpers::for_each;
use crate::system::access::QueryCondition;
use crate::system::param::query::shorter;
use crate::world::World;
use std::any::TypeId;
use std::cell::{Ref, RefMut};
use std::rc::Rc;

/// Describes data that can be retrieved for each entity in a query.
///
/// Implementations define how query data is accessed and fetched. The
/// supported types include component references, [`Entity`], `Option`,
/// and tuples of query data.
pub trait QueryData: QueryDataInternal {}

/// Extends [`QueryData`] with mutable access to query data.
///
/// Implemented for query data that can provide mutable component references.
pub trait QueryDataMut: QueryData + QueryDataMutInternal {}

use internal::*;
pub(crate) mod internal {
    use super::*;

    /// Internal interface for describing and retrieving query data.
    ///
    /// Implementations define the access requirements, matching conditions,
    /// retrieval state, and fetching behavior of a query data type.
    pub trait QueryDataInternal {
        /// The item returned when fetching this query data.
        type Item<'w>;

        /// The item returned when fetching an individual part of this query data.
        type Part<'w>;

        /// The owned representation of this query data.
        type Owned: 'static;

        /// The combined mutability requirement of this query data.
        type Mutability: Mutability;

        /// The state used to retrieve this query data from a world.
        type State<'w>: Copy;

        /// Adds this query data's component access requirements to `out`.
        ///
        /// Each entry contains a component type ID and whether the access is
        /// mutable.
        fn access(out: &mut Vec<(TypeId, bool)>);

        /// Returns the component-presence condition required by this query data.
        fn condition() -> QueryCondition;

        /// Creates the state used to retrieve this query data from `world`.
        fn state(world: &World) -> Self::State<'_>;

        /// Returns the component slots used to drive iteration, if any.
        fn driver(state: Self::State<'_>) -> Option<&[usize]>;

        /// Determines whether the specified entity slot matches this query data.
        fn matches(state: Self::State<'_>, slot: usize) -> bool;

        /// Fetches this query data for the specified entity slot.
        fn fetch(state: Self::State<'_>, slot: usize) -> Self::Item<'_>;

        /// Fetches the individual parts of this query data for the specified slot.
        fn fetch_part(state: Self::State<'_>, slot: usize) -> Self::Part<'_>;

        /// Fetches the owned representation of this query data for the specified slot.
        fn fetch_owned(world: &Rc<World>, slot: usize) -> Self::Owned;
    }

    /// Internal interface for query data that supports mutable access.
    ///
    /// Extends [`QueryDataInternal`] with support for fetching query data
    /// through mutable access.
    pub trait QueryDataMutInternal: QueryDataInternal {
        /// The item returned when fetching this query data mutably.
        ///
        /// For mutable query data, this is the mutable counterpart of [`QueryDataInternal::Item`].
        type ItemMut<'w>;

        /// Fetches this query data mutably for the specified entity slot.
        fn fetch_mut(state: Self::State<'_>, slot: usize) -> Self::ItemMut<'_>;
    }

    /// Describes the mutability requirements of query data.
    pub trait Mutability {
        /// Combines this mutability requirement with another.
        ///
        /// The resulting type represents the combined mutability requirements.
        type Or<M: Mutability>: Mutability;
    }

    /// Marks query data as requiring read-only access.
    pub struct ReadOnly;

    /// Marks query data as requiring mutable access.
    pub struct Mutable;

    impl Mutability for ReadOnly {
        type Or<M: Mutability> = M;
    }
    impl Mutability for Mutable {
        type Or<M: Mutability> = Mutable;
    }
}

/// Returns the occupied component slots of a storage, or an empty slice
/// when no storage exists.
pub(crate) fn storage_slots<T: Component>(storage: Option<&ComponentStorage<T>>) -> &[usize] {
    storage.map_or(&[], ComponentStorage::slots)
}

/// Returns the component cell at the specified slot.
///
/// # Panics
///
/// Panics if the storage is missing or the slot does not contain a component.
fn storage_cell<T: Component>(storage: Option<&ComponentStorage<T>>, slot: usize) -> &Slot<T> {
    storage
        .and_then(|storage| storage.cell(slot))
        .expect("fetched a slot that does not match the query")
}

// --- () ---

impl QueryData for () {}
impl QueryDataInternal for () {
    type Item<'w> = ();
    type Part<'w> = ();
    type Owned = ();
    type Mutability = ReadOnly;
    type State<'w> = ();

    fn access(_: &mut Vec<(TypeId, bool)>) {}

    fn condition() -> QueryCondition {
        QueryCondition::True
    }

    fn state(_: &World) -> Self::State<'_> {
        ()
    }

    fn driver(_: Self::State<'_>) -> Option<&[usize]> {
        None
    }

    fn matches(_: Self::State<'_>, _: usize) -> bool {
        true
    }

    fn fetch(_: Self::State<'_>, _: usize) -> Self::Item<'_> {
        ()
    }

    fn fetch_part(_: Self::State<'_>, _: usize) -> Self::Part<'_> {
        ()
    }

    fn fetch_owned(_: &Rc<World>, _: usize) -> Self::Owned {
        ()
    }
}

// --- Entity ---

impl QueryData for Entity {}
impl QueryDataInternal for Entity {
    type Item<'w> = Entity;
    type Part<'w> = Entity;
    type Owned = Entity;
    type Mutability = ReadOnly;
    type State<'w> = &'w [EntityData];

    fn access(_: &mut Vec<(TypeId, bool)>) {}

    fn condition() -> QueryCondition {
        QueryCondition::True
    }

    fn state(world: &World) -> Self::State<'_> {
        world.entity_slots()
    }

    fn driver(_: Self::State<'_>) -> Option<&[usize]> {
        None
    }

    fn matches(_: Self::State<'_>, _: usize) -> bool {
        true
    }

    fn fetch(state: Self::State<'_>, slot: usize) -> Self::Item<'_> {
        state[slot].id
    }

    fn fetch_part(state: Self::State<'_>, slot: usize) -> Self::Part<'_> {
        state[slot].id
    }

    fn fetch_owned(world: &Rc<World>, slot: usize) -> Self::Owned {
        world.entity_slots()[slot].id
    }
}

// --- &T ---

impl<T: Component> QueryData for &T {}
impl<T: Component> QueryDataInternal for &T {
    type Item<'w> = Ref<'w, T>;
    type Part<'w> = Ref<'w, T>;
    type Owned = Shared<T>;
    type Mutability = ReadOnly;
    type State<'w> = Option<&'w ComponentStorage<T>>;

    fn access(out: &mut Vec<(TypeId, bool)>) {
        out.push((TypeId::of::<T>(), false));
    }

    fn condition() -> QueryCondition {
        QueryCondition::Has(TypeId::of::<T>())
    }

    fn state(world: &World) -> Self::State<'_> {
        world.storage()
    }

    fn driver(state: Self::State<'_>) -> Option<&[usize]> {
        Some(storage_slots(state))
    }

    fn matches(state: Self::State<'_>, slot: usize) -> bool {
        state.is_some_and(|storage| storage.contains(slot))
    }

    fn fetch(state: Self::State<'_>, slot: usize) -> Self::Item<'_> {
        storage_cell(state, slot).borrow()
    }

    fn fetch_part(state: Self::State<'_>, slot: usize) -> Self::Part<'_> {
        Self::fetch(state, slot)
    }

    fn fetch_owned(world: &Rc<World>, slot: usize) -> Self::Owned {
        Shared::new(world, slot)
    }
}

// --- &mut T ---

impl<T: Component> QueryData for &mut T {}
impl<T: Component> QueryDataInternal for &mut T {
    type Item<'w> = Ref<'w, T>;
    type Part<'w> = RefMut<'w, T>;
    type Owned = Exclusive<T>;
    type Mutability = Mutable;
    type State<'w> = Option<&'w ComponentStorage<T>>;

    fn access(out: &mut Vec<(TypeId, bool)>) {
        out.push((TypeId::of::<T>(), true));
    }

    fn condition() -> QueryCondition {
        QueryCondition::Has(TypeId::of::<T>())
    }

    fn state(world: &World) -> Self::State<'_> {
        world.storage()
    }

    fn driver(state: Self::State<'_>) -> Option<&[usize]> {
        Some(storage_slots(state))
    }

    fn matches(state: Self::State<'_>, slot: usize) -> bool {
        state.is_some_and(|storage| storage.contains(slot))
    }

    fn fetch(state: Self::State<'_>, slot: usize) -> Self::Item<'_> {
        storage_cell(state, slot).borrow()
    }

    fn fetch_part(state: Self::State<'_>, slot: usize) -> Self::Part<'_> {
        storage_cell(state, slot).borrow_mut()
    }

    fn fetch_owned(world: &Rc<World>, slot: usize) -> Self::Owned {
        Exclusive::new(world, slot)
    }
}

impl<T: Component> QueryDataMut for &mut T {}
impl<T: Component> QueryDataMutInternal for &mut T {
    type ItemMut<'w> = RefMut<'w, T>;

    fn fetch_mut(state: Self::State<'_>, slot: usize) -> Self::ItemMut<'_> {
        Self::fetch_part(state, slot)
    }
}

// --- Option ---

impl<D: QueryData> QueryData for Option<D> {}
impl<D: QueryData> QueryDataInternal for Option<D> {
    type Item<'w> = Option<D::Item<'w>>;
    type Part<'w> = Option<D::Part<'w>>;
    type Owned = Option<D::Owned>;
    type Mutability = D::Mutability;
    type State<'w> = D::State<'w>;

    fn access(out: &mut Vec<(TypeId, bool)>) {
        D::access(out)
    }

    fn condition() -> QueryCondition {
        QueryCondition::True
    }

    fn state(world: &World) -> Self::State<'_> {
        D::state(world)
    }

    fn driver(_: Self::State<'_>) -> Option<&[usize]> {
        None
    }

    fn matches(_: Self::State<'_>, _: usize) -> bool {
        true
    }

    fn fetch(state: Self::State<'_>, slot: usize) -> Self::Item<'_> {
        if D::matches(state, slot) {
            Some(D::fetch(state, slot))
        } else {
            None
        }
    }

    fn fetch_part(state: Self::State<'_>, slot: usize) -> Self::Part<'_> {
        if D::matches(state, slot) {
            Some(D::fetch_part(state, slot))
        } else {
            None
        }
    }

    fn fetch_owned(world: &Rc<World>, slot: usize) -> Self::Owned {
        if D::matches(D::state(world), slot) {
            Some(D::fetch_owned(world, slot))
        } else {
            None
        }
    }
}

impl<D: QueryDataMut> QueryDataMut for Option<D> {}
impl<D: QueryDataMut> QueryDataMutInternal for Option<D> {
    type ItemMut<'w> = Option<D::ItemMut<'w>>;

    fn fetch_mut(state: Self::State<'_>, slot: usize) -> Self::ItemMut<'_> {
        if D::matches(state, slot) {
            Some(D::fetch_mut(state, slot))
        } else {
            None
        }
    }
}

// --- Tuples ---

macro_rules! combined_mutability {
    ($H:ident) => {
        <$H as QueryDataInternal>::Mutability
    };
    ($H:ident, $($T:ident),+) => {
        <<$H as QueryDataInternal>::Mutability as Mutability>::Or<combined_mutability!($($T),+)>
    };
}

macro_rules! impl_query_data_tuple {
    ($($T:ident),+) => {
        impl<$($T: QueryData),+> QueryData for ($($T,)+) {}
        impl<$($T: QueryData),+> QueryDataInternal for ($($T,)+) {
            type Item<'w> = ($($T::Item<'w>,)+);
            type Part<'w> = ($($T::Part<'w>,)+);
            type Owned = ($($T::Owned,)+);
            type Mutability = combined_mutability!($($T),+);
            type State<'w> = ($($T::State<'w>,)+);

            fn access(out: &mut Vec<(TypeId, bool)>) {
                $(
                    $T::access(out);
                )+
            }

            fn condition() -> QueryCondition {
                QueryCondition::And(vec![$($T::condition(),)+])
            }

            fn state(world: &World) -> Self::State<'_> {
                ($($T::state(world),)+)
            }

            #[allow(non_snake_case)]
            fn driver(state: Self::State<'_>) -> Option<&[usize]> {
                let ($($T,)+) = state;
                let mut best = None;
                $(
                    best = shorter(best, $T::driver($T));
                )+
                best
            }

            #[allow(non_snake_case)]
            fn matches(state: Self::State<'_>, slot: usize) -> bool {
                let ($($T,)+) = state;
                true $(&& $T::matches($T, slot))+
            }

            #[allow(non_snake_case)]
            fn fetch(state: Self::State<'_>, slot: usize) -> Self::Item<'_> {
                let ($($T,)+) = state;
                ($($T::fetch($T, slot),)+)
            }

            #[allow(non_snake_case)]
            fn fetch_part(state: Self::State<'_>, slot: usize) -> Self::Part<'_> {
                let ($($T,)+) = state;
                ($($T::fetch_part($T, slot),)+)
            }

            fn fetch_owned(world: &Rc<World>, slot: usize) -> Self::Owned {
                ($($T::fetch_owned(world, slot),)+)
            }
        }

        impl<$($T: QueryData),+> QueryDataMut for ($($T,)+)
        where
            ($($T,)+): QueryDataInternal<Mutability = Mutable>,
        {}
        impl<$($T: QueryData),+> QueryDataMutInternal for ($($T,)+)
        where
            ($($T,)+): QueryDataInternal<Mutability = Mutable>,
        {
            type ItemMut<'w> = <Self as QueryDataInternal>::Part<'w>;

            fn fetch_mut(state: Self::State<'_>, slot: usize) -> Self::ItemMut<'_> {
                Self::fetch_part(state, slot)
            }
        }
    };
}

for_each!(impl_query_data_tuple; A, B, C, D, E, F, G, H, I, J, K, L);
