//! Parses a Soroban contract `.wasm` file and extracts its public interface.
//!
//! Soroban contracts compiled with `soroban-sdk`'s `#[contract]` /
//! `#[contractimpl]` / `#[contracttype]` / `#[contracterror]` /
//! `#[contractevent]` macros embed their interface as a sequence of
//! back-to-back XDR-encoded `ScSpecEntry` values inside a WASM custom
//! section named `contractspecv0`. That is the same metadata `stellar-cli`
//! reads to print `contract inspect` output, and it's the ground truth this
//! tool relies on for functions, structs, unions, enums and events.
//!
//! Storage layout (which keys a contract uses in persistent/instance/temporary
//! storage) is *not* part of that spec — it's just Rust code calling
//! `env.storage().persistent().get(&key)` — so there is no static, complete
//! way to recover it from the compiled WASM alone. We do a best-effort
//! heuristic scan (src/storage.rs) and are explicit about its limits
//! everywhere it surfaces (CLI output, generated docs, README).

use anyhow::{bail, Context, Result};
use std::io::Cursor;
use stellar_xdr::{Limited, Limits, ReadXdr, ScSpecEntry};

use crate::model::{
    ContractSpec, EnumCaseSpec, EnumSpec, EventSpec, FunctionSpec, StructFieldSpec, StructSpec,
    UnionCaseSpec, UnionSpec,
};
use crate::storage::detect_storage_keys_heuristic;
use crate::typefmt::type_to_string;

const CONTRACT_SPEC_SECTION: &str = "contractspecv0";

/// Read every custom section from a WASM module, keyed by name.
fn custom_sections(wasm_bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let mut out = Vec::new();
    for payload in wasmparser::Parser::new(0).parse_all(wasm_bytes) {
        let payload = payload.context("failed to parse WASM module")?;
        if let wasmparser::Payload::CustomSection(reader) = payload {
            out.push((reader.name().to_string(), reader.data().to_vec()));
        }
    }
    Ok(out)
}

/// Decode a `contractspecv0` custom section's raw bytes into a list of
/// `ScSpecEntry` values. The section is a flat concatenation of XDR values
/// with no outer length prefix or count, so we read entries one at a time
/// until the buffer is exhausted.
fn decode_spec_entries(bytes: &[u8]) -> Result<Vec<ScSpecEntry>> {
    let mut entries = Vec::new();
    let mut cursor = Cursor::new(bytes);
    loop {
        let pos_before = cursor.position();
        if pos_before as usize >= bytes.len() {
            break;
        }
        let mut limited = Limited::new(&mut cursor, Limits::none());
        match ScSpecEntry::read_xdr(&mut limited) {
            Ok(entry) => entries.push(entry),
            Err(e) => {
                bail!(
                    "failed to decode ScSpecEntry at byte offset {pos_before}: {e} \
                     (the contractspecv0 section may be truncated or from an \
                     unsupported soroban-sdk version)"
                );
            }
        }
        // Guard against a decoder that reports success but makes no
        // progress, which would otherwise spin forever.
        if cursor.position() == pos_before {
            bail!("XDR decoder made no progress while parsing contractspecv0 section");
        }
    }
    Ok(entries)
}

/// Parse a `.wasm` file on disk into a [`ContractSpec`].
pub fn extract_from_wasm(path: &std::path::Path) -> Result<ContractSpec> {
    let wasm_bytes = std::fs::read(path)
        .with_context(|| format!("failed to read WASM file at {}", path.display()))?;

    let sections = custom_sections(&wasm_bytes)?;

    let spec_bytes: Vec<u8> = sections
        .iter()
        .filter(|(name, _)| name == CONTRACT_SPEC_SECTION)
        .flat_map(|(_, data)| data.iter().copied())
        .collect();

    if spec_bytes.is_empty() {
        bail!(
            "no `{CONTRACT_SPEC_SECTION}` custom section found in {} — is this a \
             soroban-sdk contract built with the contract macros (not a plain wasm32 \
             binary, and not stripped of custom sections)?",
            path.display()
        );
    }

    let entries = decode_spec_entries(&spec_bytes)?;

    let mut spec = ContractSpec::default();

    for entry in entries {
        match entry {
            ScSpecEntry::FunctionV0(f) => {
                let name = f.name.to_string();
                let inputs = f
                    .inputs
                    .iter()
                    .map(|i| (i.name.to_string(), type_to_string(&i.type_)))
                    .collect();
                let outputs = f.outputs.iter().map(type_to_string).collect();
                spec.functions.insert(
                    name.clone(),
                    FunctionSpec {
                        name,
                        doc: f.doc.to_string(),
                        inputs,
                        outputs,
                    },
                );
            }
            ScSpecEntry::UdtStructV0(s) => {
                let name = s.name.to_string();
                let fields = s
                    .fields
                    .iter()
                    .map(|fld| StructFieldSpec {
                        name: fld.name.to_string(),
                        type_: type_to_string(&fld.type_),
                    })
                    .collect();
                spec.structs.insert(name.clone(), StructSpec { name, fields });
            }
            ScSpecEntry::UdtUnionV0(u) => {
                let name = u.name.to_string();
                let cases = u
                    .cases
                    .iter()
                    .map(|c| match c {
                        stellar_xdr::ScSpecUdtUnionCaseV0::VoidV0(v) => UnionCaseSpec {
                            name: v.name.to_string(),
                            tuple_types: vec![],
                        },
                        stellar_xdr::ScSpecUdtUnionCaseV0::TupleV0(t) => UnionCaseSpec {
                            name: t.name.to_string(),
                            tuple_types: t.type_.iter().map(type_to_string).collect(),
                        },
                    })
                    .collect();
                spec.unions.insert(name.clone(), UnionSpec { name, cases });
            }
            ScSpecEntry::UdtEnumV0(e) => {
                let name = e.name.to_string();
                let cases = e
                    .cases
                    .iter()
                    .map(|c| EnumCaseSpec {
                        name: c.name.to_string(),
                        value: c.value,
                    })
                    .collect();
                spec.enums.insert(
                    name.clone(),
                    EnumSpec {
                        name,
                        cases,
                        is_error: false,
                    },
                );
            }
            ScSpecEntry::UdtErrorEnumV0(e) => {
                let name = e.name.to_string();
                let cases = e
                    .cases
                    .iter()
                    .map(|c| EnumCaseSpec {
                        name: c.name.to_string(),
                        value: c.value,
                    })
                    .collect();
                spec.enums.insert(
                    name.clone(),
                    EnumSpec {
                        name,
                        cases,
                        is_error: true,
                    },
                );
            }
            ScSpecEntry::EventV0(ev) => {
                let name = ev.name.to_string();
                let prefix_topics = ev.prefix_topics.iter().map(|s| s.to_string()).collect();
                let params = ev
                    .params
                    .iter()
                    .map(|p| {
                        (
                            p.name.to_string(),
                            type_to_string(&p.type_),
                            format!("{:?}", p.location),
                        )
                    })
                    .collect();
                let data_format = format!("{:?}", ev.data_format);
                spec.events.insert(
                    name.clone(),
                    EventSpec {
                        name,
                        prefix_topics,
                        params,
                        data_format,
                    },
                );
            }
        }
    }

    spec.storage_keys_heuristic = detect_storage_keys_heuristic(&wasm_bytes, &sections);

    Ok(spec)
}
