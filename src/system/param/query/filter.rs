//! Query filters for selecting entities.
//!
//! Defines [`QueryFilter`] and its implementations, which determine whether
//! entities satisfy component-presence conditions when matching a query.
//! Includes [`With`] and [`Without`] for filtering by component presence.

use crate::component::Component;
use crate::component::storage::ComponentStorage;
use crate::helpers::for_each;
use crate::system::access::QueryCondition;
use crate::system::param::query::data::storage_slots;
use crate::system::param::query::shorter;
use crate::world::World;
use std::any::TypeId;
use std::marker::PhantomData;

/// Describes the conditions used to filter entities in a query.
///
/// Filters can be combined in tuples, requiring every filter in the tuple
/// to match.
pub trait QueryFilter: QueryFilterInternal {}

use internal::*;
pub(crate) mod internal {
    use super::*;

    /// Internal interface for describing and evaluating query filters.
    ///
    /// Implementations define the component-presence conditions, evaluation
    /// state, and matching behavior of a filter.
    pub trait QueryFilterInternal {
        /// The state required to evaluate this filter.
        type State<'w>: Copy;

        /// Returns the component-presence condition required by this filter.
        fn condition() -> QueryCondition;

        /// Creates the state required to evaluate this filter from `world`.
        fn state(world: &World) -> Self::State<'_>;

        /// Returns the component slots used to drive iteration, if any.
        fn driver(state: Self::State<'_>) -> Option<&[usize]>;

        /// Determines whether the specified entity slot satisfies this filter.
        fn matches(state: Self::State<'_>, slot: usize) -> bool;
    }
}

impl QueryFilter for () {}
impl QueryFilterInternal for () {
    type State<'w> = ();

    fn condition() -> QueryCondition {
        QueryCondition::True
    }

    fn state(_: &World) -> Self::State<'_> {}

    fn driver(_: Self::State<'_>) -> Option<&[usize]> {
        None
    }

    fn matches(_: Self::State<'_>, _: usize) -> bool {
        true
    }
}

/// Matches entities that have the specified component.
///
/// The entity must contain a component of type `T` to satisfy this filter.
/// The component is used only to determine whether the entity matches; it
/// is not included in the query data.
///
/// If the component type is not registered in the world, no entities match.
pub struct With<T: Component>(PhantomData<T>);

impl<T: Component> QueryFilter for With<T> {}
impl<T: Component> QueryFilterInternal for With<T> {
    type State<'w> = Option<&'w ComponentStorage<T>>;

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
}

/// Matches entities that do not have the specified component.
///
/// An entity satisfies this filter if it does not contain a component of
/// type `T`. The component is used only to determine whether the entity
/// matches; it is not included in the query data.
///
/// If the component type is not registered in the world, all otherwise
/// matching entities satisfy this filter.
pub struct Without<T: Component>(PhantomData<T>);

impl<T: Component> QueryFilter for Without<T> {}
impl<T: Component> QueryFilterInternal for Without<T> {
    type State<'w> = Option<&'w ComponentStorage<T>>;

    fn condition() -> QueryCondition {
        QueryCondition::Lacks(TypeId::of::<T>())
    }

    fn state(world: &World) -> Self::State<'_> {
        world.storage()
    }

    fn driver(_: Self::State<'_>) -> Option<&[usize]> {
        None
    }

    fn matches(state: Self::State<'_>, slot: usize) -> bool {
        !state.is_some_and(|storage| storage.contains(slot))
    }
}

macro_rules! impl_query_filter_tuple {
    ($($T:ident),+) => {
        impl<$($T: QueryFilter),+> QueryFilter for ($($T,)+) {}
        impl<$($T: QueryFilter),+> QueryFilterInternal for ($($T,)+) {
            type State<'w> = ($($T::State<'w>,)+);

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
        }
    };
}

for_each!(impl_query_filter_tuple; A, B, C, D, E, F, G, H, I, J, K, L);
