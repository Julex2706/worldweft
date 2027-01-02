//! Query data and filters that match either of two query types.
//!
//! [`Or`] combines two query data types or two query filters, while
//! [`Xor`] combines two query filters exclusively. When the `or_data`
//! feature is enabled, [`Xor`] can also be used as query data.
//!
//! As query data, [`Or`] and [`Xor`] contain either a `Left` value or a
//! `Right` value. They provide methods for inspecting, extracting,
//! transforming, and converting between their variants.
//!
//! As query data, [`Or`] matches a slot if either query data type
//! matches it. If both match, the left variant takes precedence.
//! [`Xor`] matches a slot if exactly one query data type matches it.
//!
//! As query filters, [`Or`] matches a slot if either filter matches it,
//! while [`Xor`] matches a slot if exactly one filter matches it.
//!
//! Query data functionality is gated behind the `or_data` feature,
//! which is disabled by default. Query filter functionality is always
//! available.
//!
//! When enabled as query data, [`Or`] and [`Xor`] can also be converted
//! to and from [`Result`] and [`Option`].

#[cfg(feature = "or_data")]
use super::QueryData;
#[cfg(feature = "or_data")]
use super::data::{Mutability, Mutable, QueryDataMut};
use super::filter::QueryFilter;
use crate::system::access::QueryCondition;
use crate::system::param::query::filter::internal::QueryFilterInternal;
use crate::world::World;
#[cfg(feature = "or_data")]
use std::any::TypeId;
#[cfg(not(feature = "or_data"))]
use std::marker::PhantomData;
#[cfg(feature = "or_data")]
use std::rc::Rc;
use worldweft::system::param::query::data::internal::{QueryDataInternal, QueryDataMutInternal};

#[cfg(feature = "or_data")]
/// A value that contains either an `L` or an `R`.
///
/// `Or` is similar to [`Result`], but uses [`Left`] and [`Right`]
/// to represent its two possible variants.
pub enum Or<L, R> {
    /// Contains a value of type `L`.
    Left(L),
    /// Contains a value of type `R`.
    Right(R),
}

#[cfg(not(feature = "or_data"))]
/// A filter that matches an entity if either of two query filters match.
///
/// When the `or_data` feature is disabled, `Or` is available only as a
/// [`QueryFilter`]. Enabling `or_data` additionally makes it available as
/// query data, with `Left` and `Right` variants.
pub struct Or<L, R>(PhantomData<(L, R)>);

#[cfg(feature = "or_data")]
impl<L, R> Or<L, R> {
    /// Returns `true` if this value is [`Left`].
    pub fn is_left(&self) -> bool {
        matches!(self, Self::Left(_))
    }

    /// Returns `true` if this value is [`Right`].
    pub fn is_right(&self) -> bool {
        matches!(self, Self::Right(_))
    }

    /// Returns a reference to the contained left value, or [`None`] if this
    /// value is [`Right`].
    pub fn left(&self) -> Option<&L> {
        match self {
            Self::Left(l) => Some(l),
            Self::Right(_) => None,
        }
    }

    /// Returns a reference to the contained right value, or [`None`] if this
    /// value is [`Left`].
    pub fn right(&self) -> Option<&R> {
        match self {
            Self::Left(_) => None,
            Self::Right(r) => Some(r),
        }
    }

    /// Returns the contained left value, or [`None`] if this value is
    /// [`Right`].
    pub fn into_left(self) -> Option<L> {
        match self {
            Self::Left(l) => Some(l),
            Self::Right(_) => None,
        }
    }

    /// Returns the contained right value, or [`None`] if this value is
    /// [`Left`].
    pub fn into_right(self) -> Option<R> {
        match self {
            Self::Left(_) => None,
            Self::Right(r) => Some(r),
        }
    }

    /// Returns the contained left value.
    ///
    /// # Panics
    ///
    /// Panics if this value is [`Right`].
    pub fn unwrap_left(self) -> L {
        match self {
            Self::Left(l) => l,
            Self::Right(_) => panic!("called unwrap_left on a Right"),
        }
    }

    /// Returns the contained right value.
    ///
    /// # Panics
    ///
    /// Panics if this value is [`Left`].
    pub fn unwrap_right(self) -> R {
        match self {
            Self::Left(_) => panic!("called unwrap_right on a Left"),
            Self::Right(r) => r,
        }
    }

    /// Maps the contained left value using the provided function.
    ///
    /// If this value is [`Right`], it is returned unchanged.
    pub fn map_left<M>(self, f: impl FnOnce(L) -> M) -> Or<M, R> {
        match self {
            Self::Left(l) => Or::Left(f(l)),
            Self::Right(r) => Or::Right(r),
        }
    }

    /// Maps the contained right value using the provided function.
    ///
    /// If this value is [`Left`], it is returned unchanged.
    pub fn map_right<M>(self, f: impl FnOnce(R) -> M) -> Or<L, M> {
        match self {
            Self::Left(l) => Or::Left(l),
            Self::Right(r) => Or::Right(f(r)),
        }
    }

    /// Maps the contained value using the corresponding function.
    ///
    /// The left function is called for [`Left`], and the right
    /// function is called for [`Right`].
    pub fn map<M, N>(self, l: impl FnOnce(L) -> M, r: impl FnOnce(R) -> N) -> Or<M, N> {
        self.map_left(l).map_right(r)
    }

    /// Maps the contained left value, or returns the provided default if
    /// this value is [`Right`].
    pub fn left_map_or<T>(self, default: T, f: impl FnOnce(L) -> T) -> T {
        match self {
            Self::Left(l) => f(l),
            Self::Right(_) => default,
        }
    }

    /// Maps the contained right value, or returns the provided default if
    /// this value is [`Left`].
    pub fn right_map_or<T>(self, default: T, f: impl FnOnce(R) -> T) -> T {
        match self {
            Self::Left(_) => default,
            Self::Right(r) => f(r),
        }
    }

    /// Maps the contained left value, or computes a default if this value
    /// is [`Right`].
    ///
    /// The default function is evaluated only when needed.
    pub fn left_map_or_else<T>(self, default: impl FnOnce() -> T, f: impl FnOnce(L) -> T) -> T {
        match self {
            Self::Left(l) => f(l),
            Self::Right(_) => default(),
        }
    }

    /// Maps the contained right value, or computes a default if this value
    /// is [`Left`].
    ///
    /// The default function is evaluated only when needed.
    pub fn right_map_or_else<T>(self, default: impl FnOnce() -> T, f: impl FnOnce(R) -> T) -> T {
        match self {
            Self::Left(_) => default(),
            Self::Right(r) => f(r),
        }
    }

    /// Swaps the left and right variants.
    ///
    /// A [`Left`] value becomes [`Right`], and a
    /// [`Right`] value becomes [`Left`].
    pub fn flip(self) -> Or<R, L> {
        match self {
            Self::Left(l) => Or::Right(l),
            Self::Right(r) => Or::Left(r),
        }
    }
}

#[cfg(feature = "or_data")]
/// Converts an [`Or`] into a [`Result`].
///
/// [`Left`] becomes [`Ok`], and [`Right`] becomes
/// [`Err`].
impl<L, R> From<Or<L, R>> for Result<L, R> {
    fn from(value: Or<L, R>) -> Self {
        match value {
            Or::Left(l) => Ok(l),
            Or::Right(r) => Err(r),
        }
    }
}

#[cfg(feature = "or_data")]
/// Converts an [`Or`] into an [`Option`].
///
/// [`Left`] becomes [`Some`], while [`Right`] becomes
/// [`None`]. The right value is discarded.
impl<L, R> From<Or<L, R>> for Option<L> {
    fn from(value: Or<L, R>) -> Self {
        value.into_left()
    }
}

#[cfg(feature = "or_data")]
/// Converts a [`Result`] into an [`Or`].
///
/// [`Ok`] becomes [`Left`], and [`Err`] becomes
/// [`Right`].
impl<L, R> From<Result<L, R>> for Or<L, R> {
    fn from(value: Result<L, R>) -> Self {
        match value {
            Ok(l) => Or::Left(l),
            Err(r) => Or::Right(r),
        }
    }
}

#[cfg(feature = "or_data")]
/// Converts an [`Option`] into an [`Or`].
///
/// [`Some`] becomes [`Left`], while [`None`] becomes
/// [`Right`] containing [`Default::default()`].
impl<L, R: Default> From<Option<L>> for Or<L, R> {
    fn from(value: Option<L>) -> Self {
        match value {
            Some(l) => Or::Left(l),
            None => Or::Right(R::default()),
        }
    }
}

#[cfg(feature = "or_data")]
impl<L: QueryData, R: QueryData> QueryData for Or<L, R> {}

#[cfg(feature = "or_data")]
impl<L: QueryData, R: QueryData> QueryDataInternal for Or<L, R> {
    type Item<'w> = Or<L::Item<'w>, R::Item<'w>>;
    type Part<'w> = Or<L::Part<'w>, R::Part<'w>>;
    type Owned = Or<L::Owned, R::Owned>;
    type Mutability = <L::Mutability as Mutability>::Or<R::Mutability>;
    type State<'w> = (L::State<'w>, R::State<'w>);

    fn access(out: &mut Vec<(TypeId, bool)>) {
        L::access(out);
        R::access(out);
    }

    fn condition() -> QueryCondition {
        QueryCondition::Or(vec![L::condition(), R::condition()])
    }

    fn state(world: &World) -> Self::State<'_> {
        (L::state(world), R::state(world))
    }

    fn driver(_: Self::State<'_>) -> Option<&[usize]> {
        None
    }

    fn matches(state: Self::State<'_>, slot: usize) -> bool {
        L::matches(state.0, slot) || R::matches(state.1, slot)
    }

    fn fetch(state: Self::State<'_>, slot: usize) -> Self::Item<'_> {
        if L::matches(state.0, slot) {
            Or::Left(L::fetch(state.0, slot))
        } else {
            Or::Right(R::fetch(state.1, slot))
        }
    }

    fn fetch_part(state: Self::State<'_>, slot: usize) -> Self::Part<'_> {
        if L::matches(state.0, slot) {
            Or::Left(L::fetch_part(state.0, slot))
        } else {
            Or::Right(R::fetch_part(state.1, slot))
        }
    }

    fn fetch_owned(world: &Rc<World>, slot: usize) -> Self::Owned {
        let state = (L::state(world), R::state(world));

        if L::matches(state.0, slot) {
            Or::Left(L::fetch_owned(world, slot))
        } else {
            Or::Right(R::fetch_owned(world, slot))
        }
    }
}

#[cfg(feature = "or_data")]
impl<L: QueryData, R: QueryData> QueryDataMut for Or<L, R> where
    Or<L, R>: for<'w> QueryData<State<'w> = (L::State<'w>, R::State<'w>), Mutability = Mutable>
{
}

#[cfg(feature = "or_data")]
impl<L: QueryData, R: QueryData> QueryDataMutInternal for Or<L, R>
where
    Or<L, R>: for<'w> QueryData<State<'w> = (L::State<'w>, R::State<'w>), Mutability = Mutable>,
{
    type ItemMut<'w> = Or<L::Part<'w>, R::Part<'w>>;

    fn fetch_mut(state: Self::State<'_>, slot: usize) -> Self::ItemMut<'_> {
        if L::matches(state.0, slot) {
            Or::Left(L::fetch_part(state.0, slot))
        } else {
            Or::Right(R::fetch_part(state.1, slot))
        }
    }
}

#[cfg(feature = "or_data")]
/// Combines two query filters, matching entities that satisfy exactly one
/// of the filters. As query data, it contains either a `Left` or `Right`
/// value when exactly one query data type matches.
///
/// An entity does not match if both filters match or neither filter matches.
///
/// # Examples
///
/// ```
/// # use worldweft::prelude::*;
///
/// # #[derive(Component)]
/// # struct Position;
/// # #[derive(Component)]
/// # struct Velocity;
///
/// // Matches entities with `Position` but without `Velocity`, or vice versa.
/// type Filter = Xor<With<Position>, With<Velocity>>;
/// ```
pub enum Xor<L, R> {
    /// Contains a value of type `L`.
    Left(L),
    /// Contains a value of type `R`.
    Right(R),
}

#[cfg(not(feature = "or_data"))]
/// Combines two query filters, matching entities that satisfy exactly one
/// of the filters.
///
/// An entity does not match if both filters match or neither filter matches.
///
/// # Examples
///
/// ```
/// # use worldweft::prelude::*;
///
/// # #[derive(Component)]
/// # struct Position;
/// # #[derive(Component)]
/// # struct Velocity;
///
/// // Matches entities with `Position` but without `Velocity`, or vice versa.
/// type Filter = Xor<With<Position>, With<Velocity>>;
/// ```
pub struct Xor<L, R>(PhantomData<(L, R)>);

#[cfg(feature = "or_data")]
impl<L, R> Xor<L, R> {
    /// Returns `true` if this value is [`Xor::Left`].
    pub fn is_left(&self) -> bool {
        matches!(self, Xor::Left(_))
    }

    /// Returns `true` if this value is [`Xor::Right`].
    pub fn is_right(&self) -> bool {
        matches!(self, Xor::Right(_))
    }

    /// Returns a reference to the contained left value, or [`None`] if this
    /// value is [`Xor::Right`].
    pub fn left(&self) -> Option<&L> {
        match self {
            Xor::Left(l) => Some(l),
            Xor::Right(_) => None,
        }
    }

    /// Returns a reference to the contained right value, or [`None`] if this
    /// value is [`Xor::Left`].
    pub fn right(&self) -> Option<&R> {
        match self {
            Xor::Left(_) => None,
            Xor::Right(r) => Some(r),
        }
    }

    /// Returns the contained left value, or [`None`] if this value is
    /// [`Xor::Right`].
    pub fn into_left(self) -> Option<L> {
        match self {
            Xor::Left(l) => Some(l),
            Xor::Right(_) => None,
        }
    }

    /// Returns the contained right value, or [`None`] if this value is
    /// [`Xor::Left`].
    pub fn into_right(self) -> Option<R> {
        match self {
            Xor::Left(_) => None,
            Xor::Right(r) => Some(r),
        }
    }

    /// Returns the contained left value.
    ///
    /// # Panics
    ///
    /// Panics if this value is [`Xor::Right`].
    pub fn unwrap_left(self) -> L {
        match self {
            Xor::Left(l) => l,
            Xor::Right(_) => panic!("called unwrap_left on a Right"),
        }
    }

    /// Returns the contained right value.
    ///
    /// # Panics
    ///
    /// Panics if this value is [`Xor::Left`].
    pub fn unwrap_right(self) -> R {
        match self {
            Xor::Left(_) => panic!("called unwrap_right on a Left"),
            Xor::Right(r) => r,
        }
    }

    /// Maps the contained left value using the provided function.
    ///
    /// If this value is [`Xor::Right`], it is returned unchanged.
    pub fn map_left<M>(self, f: impl FnOnce(L) -> M) -> Xor<M, R> {
        match self {
            Xor::Left(l) => Xor::Left(f(l)),
            Xor::Right(r) => Xor::Right(r),
        }
    }

    /// Maps the contained right value using the provided function.
    ///
    /// If this value is [`Xor::Left`], it is returned unchanged.
    pub fn map_right<M>(self, f: impl FnOnce(R) -> M) -> Xor<L, M> {
        match self {
            Xor::Left(l) => Xor::Left(l),
            Xor::Right(r) => Xor::Right(f(r)),
        }
    }

    /// Maps the contained value using the corresponding function.
    ///
    /// The left function is called for [`Xor::Left`], and the right
    /// function is called for [`Xor::Right`].
    pub fn map<M, N>(self, l: impl FnOnce(L) -> M, r: impl FnOnce(R) -> N) -> Xor<M, N> {
        self.map_left(l).map_right(r)
    }

    /// Maps the contained left value, or returns the provided default if
    /// this value is [`Xor::Right`].
    pub fn left_map_or<T>(self, default: T, f: impl FnOnce(L) -> T) -> T {
        match self {
            Xor::Left(l) => f(l),
            Xor::Right(_) => default,
        }
    }

    /// Maps the contained right value, or returns the provided default if
    /// this value is [`Xor::Left`].
    pub fn right_map_or<T>(self, default: T, f: impl FnOnce(R) -> T) -> T {
        match self {
            Xor::Left(_) => default,
            Xor::Right(r) => f(r),
        }
    }

    /// Maps the contained left value, or computes a default if this value
    /// is [`Xor::Right`].
    ///
    /// The default function is evaluated only when needed.
    pub fn left_map_or_else<T>(self, default: impl FnOnce() -> T, f: impl FnOnce(L) -> T) -> T {
        match self {
            Xor::Left(l) => f(l),
            Xor::Right(_) => default(),
        }
    }

    /// Maps the contained right value, or computes a default if this value
    /// is [`Xor::Left`].
    ///
    /// The default function is evaluated only when needed.
    pub fn right_map_or_else<T>(self, default: impl FnOnce() -> T, f: impl FnOnce(R) -> T) -> T {
        match self {
            Xor::Left(_) => default(),
            Xor::Right(r) => f(r),
        }
    }

    /// Swaps the left and right variants.
    ///
    /// A [`Xor::Left`] value becomes [`Xor::Right`], and a
    /// [`Xor::Right`] value becomes [`Xor::Left`].
    pub fn flip(self) -> Xor<R, L> {
        match self {
            Xor::Left(l) => Xor::Right(l),
            Xor::Right(r) => Xor::Left(r),
        }
    }
}

#[cfg(feature = "or_data")]
/// Converts an [`Xor`] into a [`Result`].
///
/// [`Xor::Left`] becomes [`Ok`], and [`Xor::Right`] becomes
/// [`Err`].
impl<L, R> From<Xor<L, R>> for Result<L, R> {
    fn from(value: Xor<L, R>) -> Self {
        match value {
            Xor::Left(l) => Ok(l),
            Xor::Right(r) => Err(r),
        }
    }
}

#[cfg(feature = "or_data")]
/// Converts an [`Xor`] into an [`Option`].
///
/// [`Xor::Left`] becomes [`Some`], while [`Xor::Right`] becomes
/// [`None`]. The right value is discarded.
impl<L, R> From<Xor<L, R>> for Option<L> {
    fn from(value: Xor<L, R>) -> Self {
        value.into_left()
    }
}

#[cfg(feature = "or_data")]
/// Converts a [`Result`] into an [`Xor`].
///
/// [`Ok`] becomes [`Xor::Left`], and [`Err`] becomes
/// [`Xor::Right`].
impl<L, R> From<Result<L, R>> for Xor<L, R> {
    fn from(value: Result<L, R>) -> Self {
        match value {
            Ok(l) => Xor::Left(l),
            Err(r) => Xor::Right(r),
        }
    }
}

#[cfg(feature = "or_data")]
/// Converts an [`Option`] into an [`Xor`].
///
/// [`Some`] becomes [`Xor::Left`], while [`None`] becomes
/// [`Xor::Right`] containing [`Default::default()`].
impl<L, R: Default> From<Option<L>> for Xor<L, R> {
    fn from(value: Option<L>) -> Self {
        match value {
            Some(l) => Xor::Left(l),
            None => Xor::Right(R::default()),
        }
    }
}

#[cfg(feature = "or_data")]
impl<L: QueryData, R: QueryData> QueryData for Xor<L, R> {}

#[cfg(feature = "or_data")]
impl<L: QueryData, R: QueryData> QueryDataInternal for Xor<L, R> {
    type Item<'w> = Xor<L::Item<'w>, R::Item<'w>>;
    type Part<'w> = Xor<L::Part<'w>, R::Part<'w>>;
    type Owned = Xor<L::Owned, R::Owned>;
    type Mutability = <L::Mutability as Mutability>::Or<R::Mutability>;
    type State<'w> = (L::State<'w>, R::State<'w>);

    fn access(out: &mut Vec<(TypeId, bool)>) {
        L::access(out);
        R::access(out);
    }

    fn condition() -> QueryCondition {
        QueryCondition::Or(vec![
            QueryCondition::And(vec![
                L::condition(),
                QueryCondition::Not(Box::new(R::condition())),
            ]),
            QueryCondition::And(vec![
                QueryCondition::Not(Box::new(L::condition())),
                R::condition(),
            ]),
        ])
    }

    fn state(world: &World) -> Self::State<'_> {
        (L::state(world), R::state(world))
    }

    fn driver(_: Self::State<'_>) -> Option<&[usize]> {
        None
    }

    fn matches(state: Self::State<'_>, slot: usize) -> bool {
        L::matches(state.0, slot) ^ R::matches(state.1, slot)
    }

    fn fetch(state: Self::State<'_>, slot: usize) -> Self::Item<'_> {
        if L::matches(state.0, slot) {
            Xor::Left(L::fetch(state.0, slot))
        } else {
            Xor::Right(R::fetch(state.1, slot))
        }
    }

    fn fetch_part(state: Self::State<'_>, slot: usize) -> Self::Part<'_> {
        if L::matches(state.0, slot) {
            Xor::Left(L::fetch_part(state.0, slot))
        } else {
            Xor::Right(R::fetch_part(state.1, slot))
        }
    }

    fn fetch_owned(world: &Rc<World>, slot: usize) -> Self::Owned {
        let state = (L::state(world), R::state(world));

        if L::matches(state.0, slot) {
            Xor::Left(L::fetch_owned(world, slot))
        } else {
            Xor::Right(R::fetch_owned(world, slot))
        }
    }
}

#[cfg(feature = "or_data")]
impl<L: QueryData, R: QueryData> QueryDataMut for Xor<L, R> where
    Xor<L, R>: for<'w> QueryData<State<'w> = (L::State<'w>, R::State<'w>), Mutability = Mutable>
{
}
#[cfg(feature = "or_data")]
impl<L: QueryData, R: QueryData> QueryDataMutInternal for Xor<L, R>
where
    Xor<L, R>: for<'w> QueryData<State<'w> = (L::State<'w>, R::State<'w>), Mutability = Mutable>,
{
    type ItemMut<'w> = Xor<L::Part<'w>, R::Part<'w>>;

    fn fetch_mut(state: Self::State<'_>, slot: usize) -> Self::ItemMut<'_> {
        if L::matches(state.0, slot) {
            Xor::Left(L::fetch_part(state.0, slot))
        } else {
            Xor::Right(R::fetch_part(state.1, slot))
        }
    }
}

impl<L: QueryFilter, R: QueryFilter> QueryFilter for Or<L, R> {}

impl<L: QueryFilter, R: QueryFilter> QueryFilterInternal for Or<L, R> {
    type State<'w> = (L::State<'w>, R::State<'w>);

    fn condition() -> QueryCondition {
        QueryCondition::Or(vec![L::condition(), R::condition()])
    }

    fn state(world: &World) -> Self::State<'_> {
        (L::state(world), R::state(world))
    }

    fn driver(_: Self::State<'_>) -> Option<&[usize]> {
        None
    }

    fn matches(state: Self::State<'_>, slot: usize) -> bool {
        L::matches(state.0, slot) || R::matches(state.1, slot)
    }
}

impl<L: QueryFilter, R: QueryFilter> QueryFilter for Xor<L, R> {}

impl<L: QueryFilter, R: QueryFilter> QueryFilterInternal for Xor<L, R> {
    type State<'w> = (L::State<'w>, R::State<'w>);

    fn condition() -> QueryCondition {
        QueryCondition::Or(vec![
            QueryCondition::And(vec![
                L::condition(),
                QueryCondition::Not(Box::new(R::condition())),
            ]),
            QueryCondition::And(vec![
                QueryCondition::Not(Box::new(L::condition())),
                R::condition(),
            ]),
        ])
    }

    fn state(world: &World) -> Self::State<'_> {
        (L::state(world), R::state(world))
    }

    fn driver(_: Self::State<'_>) -> Option<&[usize]> {
        None
    }

    fn matches(state: Self::State<'_>, slot: usize) -> bool {
        L::matches(state.0, slot) ^ R::matches(state.1, slot)
    }
}
