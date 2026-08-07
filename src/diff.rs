//! Computes a structured, serializable diff between two [`ContractSpec`]s.
//! This is the sole input to the LLM generation step (src/llm.rs) and to the
//! offline template fallback (src/templates.rs) — everything downstream is
//! derived from this diff, never from the raw WASM again.

use serde::Serialize;
use std::collections::BTreeMap;

use crate::model::{
    ContractSpec, EnumSpec, EventSpec, FunctionSpec, StructSpec, UnionSpec,
};

#[derive(Debug, Clone, Serialize)]
pub struct Changed<T> {
    pub old: T,
    pub new: T,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SetDiff<T> {
    pub added: Vec<T>,
    pub removed: Vec<T>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct FunctionDiff {
    pub added: Vec<FunctionSpec>,
    pub removed: Vec<FunctionSpec>,
    /// Functions with the same name present in both builds but a different
    /// signature (inputs and/or outputs changed).
    pub changed: Vec<Changed<FunctionSpec>>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct StructDiff {
    pub added: Vec<StructSpec>,
    pub removed: Vec<StructSpec>,
    pub changed: Vec<Changed<StructSpec>>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct UnionDiff {
    pub added: Vec<UnionSpec>,
    pub removed: Vec<UnionSpec>,
    pub changed: Vec<Changed<UnionSpec>>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct EnumDiff {
    pub added: Vec<EnumSpec>,
    pub removed: Vec<EnumSpec>,
    pub changed: Vec<Changed<EnumSpec>>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct EventDiff {
    pub added: Vec<EventSpec>,
    pub removed: Vec<EventSpec>,
    pub changed: Vec<Changed<EventSpec>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageKeyDiff {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    /// True when there is any added or removed key. Storage layout changes
    /// are the ones most likely to need a manual migration script, so the
    /// generator keys off this flag.
    pub has_changes: bool,
    pub heuristic_disclaimer: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffResult {
    pub functions: FunctionDiff,
    pub structs: StructDiff,
    pub unions: UnionDiff,
    pub enums: EnumDiff,
    pub events: EventDiff,
    pub storage_keys: StorageKeyDiff,
    /// True if anything in the public interface (functions/UDTs/events)
    /// changed in a way that could break existing callers or callers'
    /// stored data. Doesn't include purely additive changes.
    pub has_breaking_changes: bool,
}

fn diff_map<T: Clone + PartialEq>(
    old: &BTreeMap<String, T>,
    new: &BTreeMap<String, T>,
) -> (Vec<T>, Vec<T>, Vec<Changed<T>>) {
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed = Vec::new();

    for (name, new_val) in new {
        match old.get(name) {
            None => added.push(new_val.clone()),
            Some(old_val) if old_val != new_val => changed.push(Changed {
                old: old_val.clone(),
                new: new_val.clone(),
            }),
            _ => {}
        }
    }
    for (name, old_val) in old {
        if !new.contains_key(name) {
            removed.push(old_val.clone());
        }
    }

    (added, removed, changed)
}

pub fn compute(old: &ContractSpec, new: &ContractSpec) -> DiffResult {
    let (f_added, f_removed, f_changed) = diff_map(&old.functions, &new.functions);
    let (s_added, s_removed, s_changed) = diff_map(&old.structs, &new.structs);
    let (u_added, u_removed, u_changed) = diff_map(&old.unions, &new.unions);
    let (e_added, e_removed, e_changed) = diff_map(&old.enums, &new.enums);
    let (ev_added, ev_removed, ev_changed) = diff_map(&old.events, &new.events);

    let old_keys: std::collections::BTreeSet<_> =
        old.storage_keys_heuristic.iter().cloned().collect();
    let new_keys: std::collections::BTreeSet<_> =
        new.storage_keys_heuristic.iter().cloned().collect();
    let key_added: Vec<String> = new_keys.difference(&old_keys).cloned().collect();
    let key_removed: Vec<String> = old_keys.difference(&new_keys).cloned().collect();
    let has_key_changes = !key_added.is_empty() || !key_removed.is_empty();

    let has_breaking_changes = !f_removed.is_empty()
        || !f_changed.is_empty()
        || !s_removed.is_empty()
        || !s_changed.is_empty()
        || !u_removed.is_empty()
        || !u_changed.is_empty()
        || !e_removed.is_empty()
        || !e_changed.is_empty()
        || !ev_removed.is_empty()
        || !ev_changed.is_empty();

    DiffResult {
        functions: FunctionDiff {
            added: f_added,
            removed: f_removed,
            changed: f_changed,
        },
        structs: StructDiff {
            added: s_added,
            removed: s_removed,
            changed: s_changed,
        },
        unions: UnionDiff {
            added: u_added,
            removed: u_removed,
            changed: u_changed,
        },
        enums: EnumDiff {
            added: e_added,
            removed: e_removed,
            changed: e_changed,
        },
        events: EventDiff {
            added: ev_added,
            removed: ev_removed,
            changed: ev_changed,
        },
        storage_keys: StorageKeyDiff {
            added: key_added,
            removed: key_removed,
            has_changes: has_key_changes,
            heuristic_disclaimer: "Storage keys are detected heuristically by scanning the \
                WASM binary for short symbol-charset strings; this list can contain false \
                positives and miss real keys. Always confirm against source before relying \
                on it for a migration.",
        },
        has_breaking_changes,
    }
}

impl DiffResult {
    pub fn is_empty(&self) -> bool {
        self.functions.added.is_empty()
            && self.functions.removed.is_empty()
            && self.functions.changed.is_empty()
            && self.structs.added.is_empty()
            && self.structs.removed.is_empty()
            && self.structs.changed.is_empty()
            && self.unions.added.is_empty()
            && self.unions.removed.is_empty()
            && self.unions.changed.is_empty()
            && self.enums.added.is_empty()
            && self.enums.removed.is_empty()
            && self.enums.changed.is_empty()
            && self.events.added.is_empty()
            && self.events.removed.is_empty()
            && self.events.changed.is_empty()
            && !self.storage_keys.has_changes
    }
}
