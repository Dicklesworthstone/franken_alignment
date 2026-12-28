//! What a decision about an action may rest on (`1ci1.2`).
//!
//! Agents leave notes for each other. A note is never a reason to let an action
//! go ahead. So the reducer and the dispatch take only types that are marked here,
//! and a type can be marked only if the type of each of its fields is.
use super::consequence::{DecisionInputs, Restriction};
use super::{ActionSpec, ElapsedTick, FrozenAction, Permit, Purpose, ResolvedTarget, Scope};
use crate::{Judgment, ReadWitness, Snapshot};
use std::collections::BTreeMap;
use std::rc::Rc;

mod sealed {
    pub trait Sealed {}
}

/// A type that the reducer or the dispatch may decide from.
///
/// ```
/// use fa_reference::action::AuthorityInput;
/// use fa_reference::action::consequence::DecisionInputs;
/// fn decides_from<T: AuthorityInput>() {}
/// decides_from::<DecisionInputs>();
/// decides_from::<Vec<u64>>();
/// ```
///
/// A note is none, and neither is anything that holds one:
///
/// ```compile_fail,E0277
/// use fa_reference::action::AuthorityInput;
/// use fa_reference::situation_rehearsal::Annotation;
/// fn decides_from<T: AuthorityInput>() {}
/// decides_from::<Annotation>();
/// ```
///
/// ```compile_fail,E0277
/// use fa_reference::action::AuthorityInput;
/// use fa_reference::situation_rehearsal::Annotation;
/// fn decides_from<T: AuthorityInput>() {}
/// decides_from::<Vec<Annotation>>();
/// ```
///
/// Other crates cannot mark a type of their own:
///
/// ```compile_fail,E0277
/// use fa_reference::action::AuthorityInput;
/// struct Mine;
/// impl AuthorityInput for Mine {}
/// ```
pub trait AuthorityInput: sealed::Sealed {}

/// Compiles only for what may decide. It does nothing when it runs.
pub(crate) fn may_decide<T: AuthorityInput>(_: &T) {}

macro_rules! plain {
    ($($type:ty),*) => { $(
        impl sealed::Sealed for $type {}
        impl AuthorityInput for $type {}
    )* };
}
plain!(
    bool,
    u8,
    u32,
    u64,
    Rc<()>,
    ElapsedTick,
    Purpose,
    Restriction
);

impl<T: AuthorityInput> sealed::Sealed for Option<T> {}
impl<T: AuthorityInput> AuthorityInput for Option<T> {}
impl<T: AuthorityInput> sealed::Sealed for Vec<T> {}
impl<T: AuthorityInput> AuthorityInput for Vec<T> {}
impl<K: AuthorityInput, V: AuthorityInput> sealed::Sealed for BTreeMap<K, V> {}
impl<K: AuthorityInput, V: AuthorityInput> AuthorityInput for BTreeMap<K, V> {}

/// The patterns name every field. One that is added later does not compile until
/// it is listed here, and it can be listed only if its own type is marked.
macro_rules! made_of {
    ($($type:ident { $($pattern:pat => ($($field:ident),*)),* })*) => { $(
        impl sealed::Sealed for $type {}
        impl AuthorityInput for $type {}
        const _: fn(&$type) = |value| match value {
            $($pattern => { $(may_decide($field);)* })*
        };
    )* };
}
made_of! {
    DecisionInputs {
        DecisionInputs { empirical, exact_disqualifier, mandatory_absent, contradiction }
            => (empirical, exact_disqualifier, mandatory_absent, contradiction)
    }
    Permit {
        Permit { issuer, attempt, action } => (issuer, attempt, action)
    }
    FrozenAction {
        FrozenAction(spec) => (spec)
    }
    ActionSpec {
        ActionSpec {
            version, scope, target, payload, required_witnesses, policy_epoch, deadline, units
        } => (version, scope, target, payload, required_witnesses, policy_epoch, deadline, units)
    }
    Scope {
        Scope { tenant, principal, run, branch, authority, purpose }
            => (tenant, principal, run, branch, authority, purpose)
    }
    ResolvedTarget {
        ResolvedTarget { adapter, object, contract_version, expected_version, generation }
            => (adapter, object, contract_version, expected_version, generation)
    }
    Judgment {
        Judgment { semantic_epoch, witnesses } => (semantic_epoch, witnesses)
    }
    Snapshot {
        Snapshot { semantic_epoch, complete, values } => (semantic_epoch, complete, values)
    }
    ReadWitness {
        ReadWitness::Exact { key, value } => (key, value),
        ReadWitness::EmptyRange { start, end } => (start, end)
    }
}
