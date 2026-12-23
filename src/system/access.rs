use crate::resource::Resource;
use crate::system::param::query::data::QueryData;
use crate::system::param::query::filter::QueryFilter;
use std::any::{TypeId, type_name};

#[derive(Default)]
pub(super) struct SystemAccess {
    params: Vec<ParamAccess>,
}

impl SystemAccess {
    pub(super) fn push(&mut self, access: ParamAccess) {
        self.params.push(access);
    }

    pub(super) fn check_conflicts(&self) {
        for (i, a) in self.params.iter().enumerate() {
            for b in &self.params[i + 1..] {
                if a.conflicts(b) {
                    panic!(
                        "systems `{}` and `{}` have conflicting parameter access; \
                         consider using `With<T>` and `Without<T>` filters to make \
                         component queries disjoint",
                        a.name, b.name,
                    );
                }
            }
        }
    }
}

pub(super) struct ParamAccess {
    name: &'static str,
    reads: Vec<TypeId>,
    writes: Vec<TypeId>,
    with: Vec<TypeId>,
    without: Vec<TypeId>,
    res_reads: Vec<TypeId>,
    res_writes: Vec<TypeId>,
}

impl ParamAccess {
    // --- Construction ---

    fn empty(name: &'static str) -> Self {
        Self {
            name,
            reads: Vec::new(),
            writes: Vec::new(),
            with: Vec::new(),
            without: Vec::new(),
            res_reads: Vec::new(),
            res_writes: Vec::new(),
        }
    }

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
        F::access(&mut access.with, &mut access.without);
        for (id, is_write) in data {
            access.with.push(id);
            if is_write {
                access.writes.push(id);
            } else {
                access.reads.push(id);
            }
        }
        access
    }

    // --- Conflict rules ---

    fn conflicts(&self, other: &Self) -> bool {
        let resource_conflict = self
            .res_writes
            .iter()
            .any(|t| other.res_reads.contains(t) || other.res_writes.contains(t))
            || other.res_writes.iter().any(|t| self.res_reads.contains(t));
        if resource_conflict {
            return true;
        }

        if self.disjoint(other) {
            return false;
        }
        self.writes
            .iter()
            .any(|t| other.reads.contains(t) || other.writes.contains(t))
            || other.writes.iter().any(|t| self.reads.contains(t))
    }

    fn disjoint(&self, other: &Self) -> bool {
        self.with.iter().any(|t| other.without.contains(t))
            || other.with.iter().any(|t| self.without.contains(t))
    }
}
