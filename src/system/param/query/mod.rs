//! Entity queries for systems.
//!
//! Provides [`Query`], which allows systems to retrieve data from entities
//! that satisfy specified component requirements and filters.
//!
//! Query data determines which components are accessed and whether they are
//! accessed immutably or mutably. Query filters impose additional requirements
//! on matching entities without contributing data to the query result.
//!
//! [`With`](filter::With) and [`Without`](filter::Without) filter entities
//! based on component presence or absence.
//! [`Or`](or::Or) and [`Xor`](or::Xor) combine filters, matching
//! entities when either filter or exactly one filter, respectively, matches.
//!
//! With the `or_data` feature enabled, [`Or`](or::Or) can also combine two
//! query data types. An entity matches if either type matches. When both
//! match, the left variant takes precedence. This feature is disabled by
//! default.
//!
//! Queries can retrieve data for individual entities, check whether an
//! entity matches, or iterate over all matching entities using `iter` or
//! `iter_mut`. Queries can also be iterated with `&query` or `&mut query`.
//! Mutable access is available when the query data supports it.
//!
//! The iteration order is unspecified.

use self::filter::QueryFilter;
use crate::entity::{Entity, EntityData};
use crate::system::access::{ParamAccess, SystemAccess};
use crate::system::param::query::data::{QueryData, QueryDataMut};
use crate::system::param::{SystemParam, SystemParamInternal};
use crate::world::World;
use std::marker::PhantomData;
use std::rc::Rc;
use std::slice;

/// Provides access to entities matching specified query data and filters.
///
/// `D` determines which components are accessed and how they are accessed.
/// It defaults to [`Entity`], allowing queries to retrieve entity identifiers
/// without explicitly specifying query data.
///
/// `F` restricts which entities match the query without adding components
/// to the returned query data. It defaults to `()`, which imposes no
/// additional filtering.
///
/// Use [`With`](filter::With) and [`Without`](filter::Without) to match
/// entities based on component presence or absence.
///
/// Queries can retrieve data for individual entities or iterate over all
/// matching entities. Mutable access is available when `D` supports mutable
/// query data.
pub struct Query<D: QueryData = Entity, F: QueryFilter = ()> {
    /// Shared ownership of the world queried by this parameter.
    world: Rc<World>,

    /// Stores the query data and filter types without owning values of them.
    _marker: PhantomData<fn() -> (D, F)>,
}

impl<D: QueryData, F: QueryFilter> Query<D, F> {
    /// Creates a query parameter for the given world.
    fn new(world: &Rc<World>) -> Self {
        Self {
            world: Rc::clone(world),
            _marker: PhantomData,
        }
    }

    /// Returns the query data for an entity if it matches the query.
    ///
    /// Returns `None` if the entity is not alive or does not satisfy the query's
    /// component requirements and filter.
    pub fn get(&self, id: Entity) -> Option<D::Item<'_>> {
        let (state, slot) = locate::<D, F>(&self.world, id)?;
        Some(D::fetch(state, slot))
    }

    /// Returns the query data if exactly one entity matches the query.
    ///
    /// Returns `None` if no entity matches or if multiple entities match.
    pub fn single(&self) -> Option<D::Item<'_>> {
        let mut iterator = self.iter();
        let single = iterator.next()?;
        iterator.next()?;
        Some(single)
    }

    /// Returns the query data for each provided entity that matches the query.
    ///
    /// Entities that are not alive or do not match the query are omitted from
    /// the returned vector. The remaining items retain the order of the input
    /// entities.
    ///
    /// If an entity occurs more than once in the input, it is included once for
    /// each occurrence.
    pub fn get_many(&self, ids: &[Entity]) -> Vec<D::Item<'_>> {
        ids.iter().flat_map(|&id| self.get(id)).collect()
    }

    /// Returns whether an entity matches the query.
    ///
    /// Returns `false` if the entity is not alive or does not satisfy the
    /// query's component requirements and filter.
    pub fn has(&self, entity: Entity) -> bool {
        self.get(entity).is_some()
    }

    /// Returns an iterator over all entities matching the query.
    ///
    /// Each item contains the query data for one matching entity. The iterator
    /// visits only entities that are alive and satisfy both the query data and
    /// filter requirements.
    ///
    /// The iteration order is unspecified.
    pub fn iter(&self) -> QueryIter<'_, D, F> {
        self.into_iter()
    }

    /// Returns the number of entities matching the query.
    ///
    /// This evaluates the query by iterating over its matching entities.
    pub fn count(&self) -> usize {
        self.iter().count()
    }

    /// Returns whether the query matches no entities.
    ///
    /// Stops after finding the first matching entity.
    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }
}

impl<D: QueryDataMut, F: QueryFilter> Query<D, F> {
    /// Returns mutable query data for an entity if it matches the query.
    ///
    /// Returns `None` if the entity is not alive or does not satisfy the query's
    /// component requirements and filter.
    ///
    /// This method is available only when the query data supports mutable
    /// access.
    pub fn get_mut(&mut self, id: Entity) -> Option<D::ItemMut<'_>> {
        let (state, slot) = locate::<D, F>(&self.world, id)?;
        Some(D::fetch_mut(state, slot))
    }

    /// Returns mutable query data if exactly one entity matches the query.
    ///
    /// Returns `None` if no entity matches or if multiple entities match.
    ///
    /// This method is available only when the query data supports mutable
    /// access.
    pub fn single_mut(&mut self) -> Option<D::ItemMut<'_>> {
        let mut iterator = self.iter_mut();
        let single = iterator.next()?;
        iterator.next()?;
        Some(single)
    }

    /// Returns an iterator over mutable query data for all entities matching
    /// the query.
    ///
    /// Each item provides mutable query data for one matching entity. The
    /// iterator visits only entities that are alive and satisfy both the
    /// query data and filter requirements.
    ///
    /// The iteration order is unspecified.
    ///
    /// This method is available only when the query data supports mutable
    /// access.
    pub fn iter_mut(&mut self) -> QueryIterMut<'_, D, F> {
        self.into_iter()
    }
}

impl<D: QueryData, F: QueryFilter> SystemParam for Query<D, F> {}
impl<D: QueryData, F: QueryFilter> SystemParamInternal for Query<D, F> {
    fn access(access: &mut SystemAccess) {
        access.push(ParamAccess::of_query::<D, F>());
    }

    fn get_param(world: &Rc<World>) -> Self {
        Query::new(world)
    }
}

/// Locates an entity and checks whether it matches the query.
///
/// Returns the query state and entity slot if the entity is alive and
/// satisfies both the query data and filter requirements.
fn locate<D: QueryData, F: QueryFilter>(
    world: &World,
    id: Entity,
) -> Option<(D::State<'_>, usize)> {
    let slot = world.slot_of(id)?;
    let data = D::state(world);
    let filter = F::state(world);
    (D::matches(data, slot) && F::matches(filter, slot)).then_some((data, slot))
}

/// Returns the shorter of two optional component slot slices.
///
/// If only one slice is present, returns that slice. If both are present,
/// returns the shorter one.
fn shorter<'w>(a: Option<&'w [usize]>, b: Option<&'w [usize]>) -> Option<&'w [usize]> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.len() < a.len() { b } else { a }),
        (a, None) => a,
        (None, b) => b,
    }
}

/// Provides candidate entity slots for query iteration.
enum Candidates<'w> {
    /// Iterates over slots containing a component used to drive the query.
    Dense(slice::Iter<'w, usize>),

    /// Scans all entity slots, skipping dead entities.
    All {
        /// All entity slots in the world.
        slots: &'w [EntityData],
        /// Index of the next slot to inspect.
        next: usize,
    },
}

/// Iterates over entity slots satisfying query data and filter requirements.
pub(crate) struct Matches<'w, D: QueryData, F: QueryFilter> {
    /// State used to evaluate query data requirements.
    data: D::State<'w>,
    /// State used to evaluate query filter requirements.
    filter: F::State<'w>,
    /// Candidate slots to inspect.
    candidates: Candidates<'w>,
}

impl<'w, D: QueryData, F: QueryFilter> Matches<'w, D, F> {
    /// Creates a matcher using the shortest available component slot list.
    ///
    /// Falls back to scanning all entity slots when neither query data nor
    /// filters provide a candidate list.
    pub(crate) fn new(world: &'w World) -> Self {
        let data = D::state(world);
        let filter = F::state(world);
        let candidates = match shorter(D::driver(data), F::driver(filter)) {
            Some(slots) => Candidates::Dense(slots.iter()),
            None => Candidates::All {
                slots: world.entity_slots(),
                next: 0,
            },
        };
        Self {
            data,
            filter,
            candidates,
        }
    }
}

impl<D: QueryData, F: QueryFilter> Iterator for Matches<'_, D, F> {
    type Item = usize;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let slot = match &mut self.candidates {
                Candidates::Dense(slots) => *slots.next()?,
                Candidates::All { slots, next } => loop {
                    let index = *next;
                    if index >= slots.len() {
                        return None;
                    }
                    *next += 1;
                    if slots[index].alive {
                        break index;
                    }
                },
            };
            if D::matches(self.data, slot) && F::matches(self.filter, slot) {
                return Some(slot);
            }
        }
    }
}

/// An iterator over the data of entities matching a query.
///
/// Each item borrows the query's world for `'w`. The iteration order is
/// unspecified. This type is returned by [`Query::iter`] and by iterating
/// over a shared reference to a [`Query`].
pub struct QueryIter<'w, D: QueryData, F: QueryFilter> {
    /// State used to find and retrieve matching query data.
    matches: Matches<'w, D, F>,
}

impl<'w, D: QueryData, F: QueryFilter> Iterator for QueryIter<'w, D, F> {
    type Item = D::Item<'w>;

    fn next(&mut self) -> Option<Self::Item> {
        let slot = self.matches.next()?;
        Some(D::fetch(self.matches.data, slot))
    }
}

/// An iterator over mutable data for entities matching a query.
///
/// Each item provides mutable query data borrowed for `'w`. The iteration
/// order is unspecified. This type is returned by [`Query::iter_mut`] and by
/// iterating over a mutable reference to a [`Query`].
pub struct QueryIterMut<'w, D: QueryDataMut, F: QueryFilter> {
    /// State used to find and retrieve matching mutable query data.
    matches: Matches<'w, D, F>,
}

impl<'w, D: QueryDataMut, F: QueryFilter> Iterator for QueryIterMut<'w, D, F> {
    type Item = D::ItemMut<'w>;

    fn next(&mut self) -> Option<Self::Item> {
        let slot = self.matches.next()?;
        Some(D::fetch_mut(self.matches.data, slot))
    }
}

impl<'w, D: QueryData, F: QueryFilter> IntoIterator for &'w Query<D, F> {
    type Item = D::Item<'w>;
    type IntoIter = QueryIter<'w, D, F>;

    fn into_iter(self) -> Self::IntoIter {
        QueryIter {
            matches: Matches::new(&self.world),
        }
    }
}

impl<'w, D: QueryDataMut, F: QueryFilter> IntoIterator for &'w mut Query<D, F> {
    type Item = D::ItemMut<'w>;
    type IntoIter = QueryIterMut<'w, D, F>;

    fn into_iter(self) -> Self::IntoIter {
        QueryIterMut {
            matches: Matches::new(&self.world),
        }
    }
}

pub mod data;

pub mod filter;

pub mod or;
