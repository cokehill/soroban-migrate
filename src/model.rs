//! In-house, simplified representation of a Soroban contract's public
//! interface, derived from the XDR `contractspecv0` custom section that the
//! `soroban-sdk` `#[contract]` / `#[contractimpl]` macros embed in every
//! compiled contract WASM.
//!
//! We deliberately flatten the XDR types into plain, comparable, serializable
//! structs so the diff engine (src/diff.rs) doesn't need to know anything
//! about XDR.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FunctionSpec {
    pub name: String,
    pub doc: String,
    /// (param name, rendered type string)
    pub inputs: Vec<(String, String)>,
    pub outputs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StructFieldSpec {
    pub name: String,
    pub type_: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StructSpec {
    pub name: String,
    pub fields: Vec<StructFieldSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnionCaseSpec {
    pub name: String,
    /// Empty for a void (unit) case, non-empty for a tuple case.
    pub tuple_types: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnionSpec {
    pub name: String,
    pub cases: Vec<UnionCaseSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnumCaseSpec {
    pub name: String,
    pub value: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnumSpec {
    pub name: String,
    pub cases: Vec<EnumCaseSpec>,
    /// True for `#[contracterror]`-style error enums (ScSpecUdtErrorEnumV0).
    pub is_error: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EventSpec {
    pub name: String,
    pub prefix_topics: Vec<String>,
    /// (param name, rendered type string, location: "Data" or "TopicList")
    pub params: Vec<(String, String, String)>,
    pub data_format: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ContractSpec {
    pub functions: BTreeMap<String, FunctionSpec>,
    pub structs: BTreeMap<String, StructSpec>,
    pub unions: BTreeMap<String, UnionSpec>,
    pub enums: BTreeMap<String, EnumSpec>,
    pub events: BTreeMap<String, EventSpec>,
    /// Heuristically-detected storage-key-like symbol literals found in the
    /// WASM binary. See src/storage.rs for how these are derived and its
    /// documented limitations — this is best-effort, not a guarantee.
    pub storage_keys_heuristic: Vec<String>,
}
