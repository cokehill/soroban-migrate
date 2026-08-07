//! Synthesizes two `.wasm` fixture files (`old_contract.wasm`,
//! `new_contract.wasm`) that mimic a real Soroban contract upgrade: same
//! contract, two versions, with a deliberate mix of additive and breaking
//! changes to exercise every branch of soroban-migrate's diff engine.
//!
//! ## Why generated instead of `cargo build --target wasm32-unknown-unknown`
//!
//! This repo's CI/dev environment doesn't have the `wasm32-unknown-unknown`
//! Rust target installed (and can't fetch it — see README "Fixtures" section
//! for the full explanation). Real soroban-sdk contract source for both
//! versions still lives in `fixtures/old_contract/` and `fixtures/new_contract/`
//! — if you have a normal Soroban toolchain, run:
//!
//! ```sh
//! cd fixtures/old_contract && cargo build --release --target wasm32-unknown-unknown
//! cd fixtures/new_contract && cargo build --release --target wasm32-unknown-unknown
//! ```
//!
//! and those will produce fully-compiled, byte-for-byte-real equivalents of
//! what this program synthesizes. What this program builds is not a
//! functioning contract (function bodies are just `unreachable`), but the
//! `contractspecv0` custom section it embeds is genuine XDR encoded with the
//! real `stellar-xdr` crate types — the exact format soroban-sdk emits — so
//! it exercises the real parsing path in `src/spec.rs`, and the data section
//! contains the same storage-key symbol strings the real contract source
//! uses, so the storage heuristic in `src/storage.rs` is exercised too.

use anyhow::Result;
use stellar_xdr::{
    Limits, ScSpecEntry, ScSpecEventDataFormat, ScSpecEventParamV0, ScSpecEventV0,
    ScSpecFunctionInputV0, ScSpecFunctionV0, ScSpecTypeDef, ScSpecUdtErrorEnumCaseV0,
    ScSpecUdtErrorEnumV0, ScSpecUdtStructFieldV0, ScSpecUdtStructV0, ScSymbol, StringM, VecM,
    WriteXdr,
};
use wasm_encoder::{
    CodeSection, ConstExpr, DataSection, ExportKind, ExportSection, Function, FunctionSection,
    MemorySection, MemoryType, Module, TypeSection,
};

fn doc(s: &str) -> StringM<1024> {
    StringM::try_from(s).unwrap()
}
fn lib() -> StringM<80> {
    StringM::try_from("").unwrap()
}
fn name60(s: &str) -> StringM<60> {
    StringM::try_from(s).unwrap()
}
fn name30(s: &str) -> StringM<30> {
    StringM::try_from(s).unwrap()
}
fn sym(s: &str) -> ScSymbol {
    ScSymbol::from(StringM::<32>::try_from(s).unwrap())
}
fn vecm<T, const MAX: u32>(items: Vec<T>) -> VecM<T, MAX> {
    VecM::try_from(items).unwrap()
}

struct FnDef {
    name: &'static str,
    inputs: Vec<(&'static str, ScSpecTypeDef)>,
    outputs: Vec<ScSpecTypeDef>,
}

fn func_entry(f: &FnDef) -> ScSpecEntry {
    ScSpecEntry::FunctionV0(ScSpecFunctionV0 {
        doc: doc(""),
        name: sym(f.name),
        inputs: vecm(
            f.inputs
                .iter()
                .map(|(n, t)| ScSpecFunctionInputV0 {
                    doc: doc(""),
                    name: name30(n),
                    type_: t.clone(),
                })
                .collect(),
        ),
        outputs: vecm(f.outputs.clone()),
    })
}

/// Builds the "old" (v1) version of a simple counter contract's spec:
/// `initialize(admin)`, `increment() -> u32`, `get_count() -> u32`, and a
/// legacy `old_get_count() -> u32` that gets removed in v2.
fn old_contract_entries() -> Vec<ScSpecEntry> {
    vec![
        func_entry(&FnDef {
            name: "initialize",
            inputs: vec![("admin", ScSpecTypeDef::Address)],
            outputs: vec![],
        }),
        func_entry(&FnDef {
            name: "increment",
            inputs: vec![],
            outputs: vec![ScSpecTypeDef::U32],
        }),
        func_entry(&FnDef {
            name: "get_count",
            inputs: vec![],
            outputs: vec![ScSpecTypeDef::U32],
        }),
        func_entry(&FnDef {
            name: "old_get_count",
            inputs: vec![],
            outputs: vec![ScSpecTypeDef::U32],
        }),
    ]
}

/// Builds the "new" (v2) version:
/// - `initialize(admin)` unchanged
/// - `increment(amount: u32) -> u32` — **breaking**: signature changed (new required param)
/// - `get_count() -> u32` unchanged
/// - `old_get_count` **removed**
/// - `reset()` **added**
/// - `CounterConfig` struct **added** (new storage-relevant UDT)
/// - `CounterError` error enum **added**
/// - `CounterChanged` event **added**
fn new_contract_entries() -> Vec<ScSpecEntry> {
    vec![
        func_entry(&FnDef {
            name: "initialize",
            inputs: vec![("admin", ScSpecTypeDef::Address)],
            outputs: vec![],
        }),
        func_entry(&FnDef {
            name: "increment",
            inputs: vec![("amount", ScSpecTypeDef::U32)],
            outputs: vec![ScSpecTypeDef::U32],
        }),
        func_entry(&FnDef {
            name: "get_count",
            inputs: vec![],
            outputs: vec![ScSpecTypeDef::U32],
        }),
        func_entry(&FnDef {
            name: "reset",
            inputs: vec![],
            outputs: vec![],
        }),
        ScSpecEntry::UdtStructV0(ScSpecUdtStructV0 {
            doc: doc("Tunable limits for the counter."),
            lib: lib(),
            name: name60("CounterConfig"),
            fields: vecm(vec![
                ScSpecUdtStructFieldV0 {
                    doc: doc(""),
                    name: name30("max"),
                    type_: ScSpecTypeDef::U32,
                },
                ScSpecUdtStructFieldV0 {
                    doc: doc(""),
                    name: name30("step"),
                    type_: ScSpecTypeDef::U32,
                },
            ]),
        }),
        ScSpecEntry::UdtErrorEnumV0(ScSpecUdtErrorEnumV0 {
            doc: doc("Errors returned by the counter contract."),
            lib: lib(),
            name: name60("CounterError"),
            cases: vecm(vec![
                ScSpecUdtErrorEnumCaseV0 {
                    doc: doc(""),
                    name: name60("NotAuthorized"),
                    value: 1,
                },
                ScSpecUdtErrorEnumCaseV0 {
                    doc: doc(""),
                    name: name60("Overflow"),
                    value: 2,
                },
            ]),
        }),
        ScSpecEntry::EventV0(ScSpecEventV0 {
            doc: doc("Emitted whenever the counter value changes."),
            lib: lib(),
            name: sym("CounterChanged"),
            prefix_topics: vecm(vec![]),
            params: vecm(vec![
                ScSpecEventParamV0 {
                    doc: doc(""),
                    name: name30("old_value"),
                    type_: ScSpecTypeDef::U32,
                    location: stellar_xdr::ScSpecEventParamLocationV0::Data,
                },
                ScSpecEventParamV0 {
                    doc: doc(""),
                    name: name30("new_value"),
                    type_: ScSpecTypeDef::U32,
                    location: stellar_xdr::ScSpecEventParamLocationV0::Data,
                },
            ]),
            data_format: ScSpecEventDataFormat::Map,
        }),
    ]
}

/// Storage-key symbols the *contract source* uses (mirrors what's actually
/// in fixtures/{old,new}_contract/src/lib.rs), embedded in the WASM data
/// section as raw bytes so src/storage.rs's heuristic scan can find them —
/// same as it would for a real compiled build using `symbol_short!`.
///
/// v1 uses "COUNT" and "ADMIN". v2 renames "COUNT" to "COUNTER" (a storage
/// layout break needing a migration) and adds "CONFIG" for the new
/// `CounterConfig` struct; "ADMIN" is unchanged.
fn old_storage_keys() -> Vec<&'static str> {
    vec!["COUNT", "ADMIN"]
}
fn new_storage_keys() -> Vec<&'static str> {
    vec!["COUNTER", "ADMIN", "CONFIG"]
}

/// Encode a list of `ScSpecEntry` as the flat, back-to-back XDR bytes
/// soroban-sdk embeds in the `contractspecv0` custom section.
fn encode_spec(entries: &[ScSpecEntry]) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    for e in entries {
        bytes.extend(e.to_xdr(Limits::none())?);
    }
    Ok(bytes)
}

/// Build a minimal, valid WASM module exporting stub (unreachable-bodied)
/// functions matching `fn_names`, with a `contractspecv0` custom section
/// containing `spec_bytes`, and a data segment containing `storage_keys`
/// (each null-byte separated, mimicking how short string literals end up
/// packed in a real compiled binary's data section).
fn build_wasm(fn_names: &[&str], spec_bytes: &[u8], storage_keys: &[&str]) -> Vec<u8> {
    let mut module = Module::new();

    // Type section: one shared type `() -> ()` for every stub export. Real
    // signatures don't matter here since bodies are never executed — the
    // real interface types live in the contractspecv0 spec section, which is
    // what soroban-migrate actually parses.
    let mut types = TypeSection::new();
    types.ty().function(vec![], vec![]);
    module.section(&types);

    // Function section: every export uses type index 0.
    let mut functions = FunctionSection::new();
    for _ in fn_names {
        functions.function(0);
    }
    module.section(&functions);

    // Memory section: a single memory, exported as "memory" (every real
    // Soroban contract has one).
    let mut memories = MemorySection::new();
    memories.memory(MemoryType {
        minimum: 1,
        maximum: None,
        memory64: false,
        shared: false,
        page_size_log2: None,
    });
    module.section(&memories);

    // Export section: export each stub function under its real name, plus
    // the memory.
    let mut exports = ExportSection::new();
    for (i, name) in fn_names.iter().enumerate() {
        exports.export(name, ExportKind::Func, i as u32);
    }
    exports.export("memory", ExportKind::Memory, 0);
    module.section(&exports);

    // Code section: every function body is just `unreachable; end` — these
    // stubs are never executed by soroban-migrate, which only reads static
    // sections.
    let mut code = CodeSection::new();
    for _ in fn_names {
        let mut f = Function::new(vec![]);
        f.instructions().unreachable().end();
        code.function(&f);
    }
    module.section(&code);

    // Data section: pack the storage-key symbol strings in, null-separated,
    // so src/storage.rs's heuristic scan has real bytes to find — same as a
    // real compiled contract using `symbol_short!("KEY")` would produce.
    let mut data_bytes = Vec::new();
    for key in storage_keys {
        data_bytes.extend_from_slice(key.as_bytes());
        data_bytes.push(0);
    }
    let mut data = DataSection::new();
    data.active(0, &ConstExpr::i32_const(0), data_bytes);
    module.section(&data);

    // Custom section: the real payload soroban-migrate parses.
    let custom = wasm_encoder::CustomSection {
        name: "contractspecv0".into(),
        data: spec_bytes.into(),
    };
    module.section(&custom);

    module.finish()
}

fn main() -> Result<()> {
    let out_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");

    let old_entries = old_contract_entries();
    let new_entries = new_contract_entries();

    let old_fn_names: Vec<&str> = vec!["initialize", "increment", "get_count", "old_get_count"];
    let new_fn_names: Vec<&str> = vec!["initialize", "increment", "get_count", "reset"];

    let old_wasm = build_wasm(
        &old_fn_names,
        &encode_spec(&old_entries)?,
        &old_storage_keys(),
    );
    let new_wasm = build_wasm(
        &new_fn_names,
        &encode_spec(&new_entries)?,
        &new_storage_keys(),
    );

    let old_path = out_dir.join("old_contract.wasm");
    let new_path = out_dir.join("new_contract.wasm");
    std::fs::write(&old_path, &old_wasm)?;
    std::fs::write(&new_path, &new_wasm)?;

    println!("Wrote {} ({} bytes)", old_path.display(), old_wasm.len());
    println!("Wrote {} ({} bytes)", new_path.display(), new_wasm.len());

    Ok(())
}
