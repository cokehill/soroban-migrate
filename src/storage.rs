//! Best-effort, heuristic detection of storage-key-like symbol literals in a
//! compiled Soroban WASM binary.
//!
//! ## Why this is heuristic, not exact
//!
//! Soroban's storage API (`env.storage().persistent()/.instance()/.temporary()`)
//! takes an arbitrary `Val` as a key — usually a `Symbol` built from a Rust
//! string literal via `symbol_short!("KEY")` or a `#[contracttype]` enum
//! variant used as a key. None of that is declared anywhere in the
//! `contractspecv0` interface section; it's just data the contract code
//! happens to construct at runtime. There is no complete, sound way to
//! recover "the storage schema" from a compiled binary without either
//! symbolic execution of the WASM or access to the original source.
//!
//! What we *can* do cheaply and reasonably reliably: `symbol_short!` and
//! `Symbol::new` literals get lowered to plain ASCII bytes stored in the
//! WASM's data segments (and short symbols are sometimes packed directly as
//! immediates, which we can't recover this way at all). We scan every data
//! segment and every custom section for short, printable, symbol-charset
//! runs (`[A-Za-z0-9_]`, Soroban's `Symbol` alphabet, 1-32 chars) and treat
//! the resulting set as *candidate* storage keys.
//!
//! This will both miss real keys (packed short symbols, keys built from
//! `Bytes`/computed values) and include false positives (any other short
//! ASCII string embedded in the binary, e.g. panic messages, other symbol
//! uses that aren't storage keys at all, like event topics or function
//! names). Treat the diff produced from this list as a prompt for manual
//! review, never as ground truth. This is stated prominently in the CLI
//! output and README.

use std::collections::BTreeSet;

const MIN_LEN: usize = 1;
const MAX_LEN: usize = 32; // Soroban Symbol limit is 32 chars.

fn is_symbol_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Scan a byte buffer for symbol-charset runs and add plausible candidates
/// to `out`. We require at least one alphabetic character so we don't pick
/// up pure numbers, and we cap length to Soroban's Symbol limit.
fn scan_buffer(buf: &[u8], out: &mut BTreeSet<String>) {
    let mut start: Option<usize> = None;
    for (i, &b) in buf.iter().enumerate() {
        if is_symbol_char(b) {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            consider_run(buf, s, i, out);
        }
    }
    if let Some(s) = start {
        consider_run(buf, s, buf.len(), out);
    }
}

fn consider_run(buf: &[u8], start: usize, end: usize, out: &mut BTreeSet<String>) {
    let len = end - start;
    if len < MIN_LEN || len > MAX_LEN {
        return;
    }
    let slice = &buf[start..end];
    if !slice.iter().any(u8::is_ascii_alphabetic) {
        return; // skip pure-numeric or pure-underscore runs
    }
    if let Ok(s) = std::str::from_utf8(slice) {
        out.insert(s.to_string());
    }
}

/// Find candidate storage-key symbols in the WASM's data segments and
/// non-spec custom sections (excluding `contractspecv0`/`contractmetav0`,
/// which are structured XDR, not raw string data, and would otherwise
/// pollute results with field/type names).
pub fn detect_storage_keys_heuristic(
    wasm_bytes: &[u8],
    custom_sections: &[(String, Vec<u8>)],
) -> Vec<String> {
    let mut candidates = BTreeSet::new();

    for payload in wasmparser::Parser::new(0).parse_all(wasm_bytes) {
        let Ok(payload) = payload else { continue };
        if let wasmparser::Payload::DataSection(reader) = payload {
            for data in reader {
                let Ok(data) = data else { continue };
                scan_buffer(data.data, &mut candidates);
            }
        }
    }

    for (name, bytes) in custom_sections {
        if name == "contractspecv0" || name == "contractmetav0" || name == "contractenvmetav0" {
            continue;
        }
        scan_buffer(bytes, &mut candidates);
    }

    candidates.into_iter().collect()
}
