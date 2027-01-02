//! Parameters for accessing exactly one matching entity.
//!
//! Provides [`Single`], which gives a system access to query data when
//! exactly one entity matches the specified query data and filter.
//!
//! Unlike [`Query`](super::query::Query), which can access zero or more
//! matching entities, `Single` requires exactly one match. The query data
//! is fetched as an owned value, so it remains available independently of
//! the entity's component storage.

use super::query::Matches;
use crate::entity::Entity;
use crate::system::access::{ParamAccess, SystemAccess};
use crate::system::param::query::data::QueryData;
use crate::system::param::query::filter::QueryFilter;
use crate::system::param::{SystemParam, SystemParamInternal};
use crate::world::World;
use std::any::type_name;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

/// Provides access to query data for exactly one matching entity.
///
/// `D` determines the query data to retrieve, while `F` restricts which
/// entities match. The filter defaults to `()`, which imposes no additional
/// filtering.
///
/// The matching entity's query data is fetched as an owned value. `Single`
/// dereferences to that value and supports mutable dereferencing when the
/// owned query data permits it.
///
/// The system panics if no entity or more than one entity matches.
pub struct Single<D: QueryData = Entity, F: QueryFilter = ()> {
    /// Owned query data fetched from the matching entity.
    item: D::Owned,

    /// Stores the filter type without owning a value of it.
    _filter: PhantomData<F>,
}

impl<D: QueryData, F: QueryFilter> Single<D, F> {
    /// Creates a single parameter from its owned query data.
    fn new(item: D::Owned) -> Self {
        Self {
            item,
            _filter: PhantomData,
        }
    }

    /// Consumes the parameter and returns its owned query data.
    ///
    /// This allows the query data to be moved out of `Single` and used without
    /// the parameter wrapper.
    pub fn into_inner(self) -> D::Owned {
        self.item
    }
}

impl<D: QueryData, F: QueryFilter> Deref for Single<D, F> {
    type Target = D::Owned;

    fn deref(&self) -> &Self::Target {
        &self.item
    }
}

impl<D: QueryData, F: QueryFilter> DerefMut for Single<D, F> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.item
    }
}

impl<D: QueryData, F: QueryFilter> SystemParam for Single<D, F> {}
impl<D: QueryData, F: QueryFilter> SystemParamInternal for Single<D, F> {
    fn access(access: &mut SystemAccess) {
        access.push(ParamAccess::of_query::<D, F>());
    }

    fn get_param(world: &Rc<World>) -> Self {
        let mut matching = Matches::<D, F>::new(world);
        let Some(slot) = matching.next() else {
            panic!(
                "Single<{}, {}> matched no entity",
                type_name::<D>(),
                type_name::<F>()
            );
        };
        if matching.next().is_some() {
            panic!(
                "Single<{}, {}> matched more than one entity",
                type_name::<D>(),
                type_name::<F>()
            );
        }
        Single::new(D::fetch_owned(world, slot))
    }
}
