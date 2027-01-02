//! Query access tracking and conflict detection.
//!
//! Represents component access requirements as logical conditions and uses
//! them to determine whether system parameters can safely access the world
//! concurrently.

use crate::resource::Resource;
use crate::system::param::query::data::QueryData;
use crate::system::param::query::filter::QueryFilter;
use std::any::{TypeId, type_name};
use std::collections::HashSet;

/// A logical condition describing the component requirements of a query.
///
/// Used to determine whether two queries can match the same entity and
/// therefore whether their component accesses may conflict.
#[derive(Clone)]
pub enum QueryCondition {
    /// An unconditional condition that always matches.
    True,

    /// An impossible condition that never matches.
    False,

    /// Requires the entity to have the specified component type.
    Has(TypeId),

    /// Requires the entity not to have the specified component type.
    Lacks(TypeId),

    /// Negates the contained condition.
    Not(Box<Self>),

    /// Requires all contained conditions to match.
    And(Vec<Self>),

    /// Requires at least one contained condition to match.
    Or(Vec<Self>),
}

impl QueryCondition {
    /// Returns whether two conditions cannot be satisfied by the same entity.
    ///
    /// Expands the conditions into possible combinations of component presence
    /// requirements and checks whether any combination is satisfiable.
    fn is_disjoint(&self, other: &Self) -> bool {
        let conditions = [self, other];
        !Self::has_satisfying_clause(&conditions, ConditionClause::default())
    }

    /// Determines whether a set of conditions has a satisfiable combination.
    ///
    /// Each recursive step processes one condition and updates the current
    /// clause with its component presence requirements. Returns `true` if at
    /// least one combination can be satisfied.
    fn has_satisfying_clause(conditions: &[&Self], mut clause: ConditionClause) -> bool {
        let Some((condition, remaining)) = conditions.split_first() else {
            return true;
        };

        match condition {
            Self::True => Self::has_satisfying_clause(remaining, clause),
            Self::False => false,
            Self::Has(id) => {
                if clause.without.contains(id) {
                    return false;
                }
                clause.with.insert(*id);
                Self::has_satisfying_clause(remaining, clause)
            }
            Self::Lacks(id) => {
                if clause.with.contains(id) {
                    return false;
                }
                clause.without.insert(*id);
                Self::has_satisfying_clause(remaining, clause)
            }
            Self::Not(child) => {
                let negated = child.as_ref().clone().negate();

                let mut expanded = Vec::with_capacity(1 + remaining.len());
                expanded.push(&negated);
                expanded.extend_from_slice(remaining);

                Self::has_satisfying_clause(&expanded, clause)
            }
            Self::And(children) => {
                let mut expanded = Vec::with_capacity(children.len() + remaining.len());
                expanded.extend(children);
                expanded.extend_from_slice(remaining);
                Self::has_satisfying_clause(&expanded, clause)
            }
            Self::Or(children) => children.iter().any(|child| {
                let mut expanded = Vec::with_capacity(1 + remaining.len());
                expanded.push(child);
                expanded.extend_from_slice(remaining);
                Self::has_satisfying_clause(&expanded, clause.clone())
            }),
        }
    }

    /// Returns the logical negation of this condition.
    ///
    /// Applies De Morgan's laws to combined conditions.
    fn negate(self) -> Self {
        match self {
            Self::True => Self::False,
            Self::False => Self::True,
            Self::Has(id) => Self::Lacks(id),
            Self::Lacks(id) => Self::Has(id),
            Self::Not(child) => *child,
            Self::And(children) => Self::Or(children.into_iter().map(Self::negate).collect()),
            Self::Or(children) => Self::And(children.into_iter().map(Self::negate).collect()),
        }
    }
}

/// Represents one possible combination of component presence requirements.
///
/// A clause is satisfiable when no component type is required to be both
/// present and absent.
#[derive(Clone, Default)]
struct ConditionClause {
    /// Component types required to be present.
    with: HashSet<TypeId>,

    /// Component types required to be absent.
    without: HashSet<TypeId>,
}

pub(crate) use internal::*;
pub(crate) mod internal {
    use super::*;

    /// Tracks the data access requirements of a system's parameters.
    ///
    /// Used to detect conflicting access to resources and components.
    /// Component access conflicts are ignored when the corresponding query
    /// conditions guarantee that the queries cannot match the same entity.
    #[derive(Default)]
    pub struct SystemAccess {
        /// Access requirements registered by the system's parameters.
        pub(super) params: Vec<ParamAccess>,
    }
}

impl SystemAccess {
    /// Registers another parameter's access requirements.
    pub(super) fn push(&mut self, access: ParamAccess) {
        self.params.push(access);
    }

    /// Checks all pairs of registered parameters for conflicting access.
    ///
    /// Panics if any two parameters have incompatible access requirements.
    pub(super) fn check_conflicts(&self) {
        for (i, a) in self.params.iter().enumerate() {
            for b in &self.params[i + 1..] {
                if a.conflicts(b) {
                    panic!(
                        "systems `{}` and `{}` have conflicting parameter access",
                        a.name, b.name,
                    );
                }
            }
        }
    }
}

/// Describes the data access requirements of a single system parameter.
///
/// Records component and resource reads and writes, as well as the query
/// condition that determines which entities the parameter can access.
pub(crate) struct ParamAccess {
    /// Name of the parameter type, used in conflict diagnostics.
    name: &'static str,

    /// Component types accessed immutably.
    reads: Vec<TypeId>,

    /// Component types accessed mutably.
    writes: Vec<TypeId>,

    /// Query condition restricting the entities this parameter can access.
    condition: QueryCondition,

    /// Resource types accessed immutably.
    res_reads: Vec<TypeId>,

    /// Resource types accessed mutably.
    res_writes: Vec<TypeId>,
}

impl ParamAccess {
    // --- Construction ---

    /// Creates an access record with no registered accesses.
    ///
    /// The query condition defaults to [`QueryCondition::True`].
    fn empty(name: &'static str) -> Self {
        Self {
            name,
            reads: Vec::new(),
            writes: Vec::new(),
            condition: QueryCondition::True,
            res_reads: Vec::new(),
            res_writes: Vec::new(),
        }
    }

    /// Creates an access record for a resource parameter.
    ///
    /// Registers the resource type as either read-only or mutable.
    pub(super) fn of_resource<T: Resource>(name: &'static str, is_write: bool) -> Self {
        let id = TypeId::of::<T>();
        let mut access = Self::empty(name);
        if is_write {
            access.res_writes.push(id);
        } else {
            access.res_reads.push(id);
        }
        access
    }

    /// Creates an access record for a query parameter.
    ///
    /// Collects the query data's component access requirements and combines
    /// its matching condition with the query filter's condition.
    ///
    /// # Panics
    ///
    /// Panics if the query accesses the same component type more than once
    /// and at least one of those accesses is mutable.
    pub(super) fn of_query<D: QueryData, F: QueryFilter>() -> Self {
        let mut data = Vec::new();
        D::access(&mut data);

        for (i, (a, a_write)) in data.iter().enumerate() {
            for (b, b_write) in &data[i + 1..] {
                if a == b && (*a_write || *b_write) {
                    panic!(
                        "query `{}` accesses the same component \
                         more than once with mutable access",
                        type_name::<D>()
                    );
                }
            }
        }

        let mut access = Self::empty(type_name::<(D, F)>());
        access.condition = QueryCondition::And(vec![D::condition(), F::condition()]);
        for (id, is_write) in data {
            if is_write {
                access.writes.push(id);
            } else {
                access.reads.push(id);
            }
        }
        access
    }

    // --- Conflict rules ---

    /// Determines whether this parameter conflicts with another parameter.
    ///
    /// Resource conflicts occur when either parameter mutably accesses a
    /// resource accessed by the other. Component conflicts occur when either
    /// parameter mutably accesses a component accessed by the other, unless
    /// their query conditions are disjoint.
    fn conflicts(&self, other: &Self) -> bool {
        let resource_conflict = self
            .res_writes
            .iter()
            .any(|t| other.res_reads.contains(t) || other.res_writes.contains(t))
            || other.res_writes.iter().any(|t| self.res_reads.contains(t));
        if resource_conflict {
            return true;
        }

        if self.condition.is_disjoint(&other.condition) {
            return false;
        }
        self.writes
            .iter()
            .any(|t| other.reads.contains(t) || other.writes.contains(t))
            || other.writes.iter().any(|t| self.reads.contains(t))
    }
}
