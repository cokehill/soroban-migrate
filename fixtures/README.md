# Fixtures

This directory contains everything `soroban-migrate` is tested against.

## What's here

- **`old_contract.wasm`** / **`new_contract.wasm`** — the two builds
  soroban-migrate's CI (and its own test suite) actually run against. These
  are what `soroban-migrate --old fixtures/old_contract.wasm --new
  fixtures/new_contract.wasm` expects.
- **`old_contract/`** / **`new_contract/`** — real `soroban-sdk` contract
  source for the same "counter" contract, v1.0.0 and v2.0.0, using the actual
  `#[contract]` / `#[contractimpl]` / `#[contracttype]` / `#[contracterror]` /
  `#[contractevent]` macros. This is what a real Soroban dev would write, and
  compiling it is how the `.wasm` files above *should* be produced.
- **`gen/`** — a small standalone Rust program (`fixture-gen`) that
  synthesizes `old_contract.wasm` / `new_contract.wasm` directly, without a
  wasm32 compiler.

## Why two ways to get the same `.wasm` files?

Compiling real `soroban-sdk` contracts requires the `wasm32-unknown-unknown`
Rust target (`rustup target add wasm32-unknown-unknown`), and `soroban-sdk`
itself pulled from crates.io. The environment this repo was built and tested
in **does not have network access to `static.rust-lang.org`** (only a
narrower allowlist including `crates.io`, `github.com`, and the Ubuntu package
mirrors), so `rustup target add` can't fetch the target's prebuilt `core`
sysroot, and there's no way to compile anything to `wasm32-unknown-unknown`
in that environment — not even a `#![no_std]` crate, which needs a
target-specific `core`.

To keep the fixtures **genuine** rather than hand-waved, `fixture-gen`
builds valid `.wasm` binaries whose `contractspecv0` custom section is real,
correctly-encoded XDR — produced with the actual `stellar-xdr` crate types
(`ScSpecEntry`, `ScSpecFunctionV0`, `ScSpecUdtStructV0`, etc.), the exact
format `soroban-sdk`'s contract macros emit. That's the section
`soroban-migrate` actually parses (see `src/spec.rs`), so this fixture
exercises the real parsing path faithfully. The function bodies in the
synthesized `.wasm` are just `unreachable` stubs — `soroban-migrate` never
executes contract code, only reads static sections, so this doesn't weaken
the test in any way that matters to what this tool does.

The data section of the synthesized `.wasm` also embeds the same storage-key
symbol strings (`COUNT`, `ADMIN`, `COUNTER`, `CONFIG`) that the real source in
`old_contract/` / `new_contract/` uses via `symbol_short!`, so the heuristic
storage-key scan in `src/storage.rs` is exercised against realistic data too.

**If you have a full Soroban toolchain available** (`rustup target add
wasm32-unknown-unknown`), you can produce fully-real, fully-compiled
replacements for the fixtures at any time:

```sh
cd fixtures/old_contract && cargo build --release --target wasm32-unknown-unknown
cd fixtures/new_contract && cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/counter_old.wasm ../old_contract.wasm
cp target/wasm32-unknown-unknown/release/counter_new.wasm ../new_contract.wasm
```

`soroban-migrate` doesn't care which path produced the `.wasm` files — both
have a real, spec-compliant `contractspecv0` section.

## What the fixtures deliberately change (v1 → v2)

| Change | Kind |
|---|---|
| `increment()` → `increment(amount: u32)` | Breaking: changed function signature |
| `old_get_count()` removed | Breaking: removed function |
| `reset()` added | Additive: new function |
| Storage key `COUNT` → `COUNTER` | Breaking: storage layout change (needs migration) |
| `CounterConfig` struct added | Additive: new UDT |
| `CounterError` error enum added | Additive: new UDT |
| `CounterChanged` event added | Additive: new event |
| `ADMIN` storage key | Unchanged (present in both) |

This mix exists specifically so `soroban-migrate diff-only` output and the
generated changelog/migration/test skeletons have at least one real example
of every diff category the tool supports.

## Regenerating the synthesized fixtures

```sh
cd fixtures/gen
cargo run
```

This overwrites `fixtures/old_contract.wasm` and `fixtures/new_contract.wasm`
in place.
