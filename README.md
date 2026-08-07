# soroban-migrate

A Rust CLI that compares two Soroban contract WASM builds and generates the
paperwork every contract upgrade needs: a changelog entry, a migration
script skeleton, and a test file skeleton — all targeting exactly what
changed, not generic boilerplate.

```
soroban-migrate --old v1.wasm --new v2.wasm --out-dir ./upgrade
```

produces:

```
upgrade/
├── CHANGELOG.md   # human-readable summary of the upgrade
├── migration.rs   # Rust migration skeleton for storage-layout changes
├── tests.rs       # Rust test stubs (soroban-sdk testutils) for changed logic
└── diff.json      # the structured diff everything else was generated from
```

## Why

Upgrading a live Soroban contract means answering three questions every
time: *what changed*, *does any stored data need to move*, and *what needs a
new test*. Today that's manual — read the diff, remember what soroban-sdk's
migration idioms look like, write it up. `soroban-migrate` automates the
first draft of all three by parsing the contract's real interface metadata
out of both WASM builds, diffing it structurally, and turning that diff into
artifacts.

## How it works

1. **Extract.** Every Soroban contract compiled with `soroban-sdk`'s
   `#[contract]` / `#[contractimpl]` / `#[contracttype]` / `#[contracterror]`
   / `#[contractevent]` macros embeds its public interface as XDR-encoded
   `ScSpecEntry` records in a WASM custom section named `contractspecv0` —
   the same metadata `stellar-cli contract inspect` reads. `soroban-migrate`
   parses that section directly (via `wasmparser` + `stellar-xdr`) to
   recover every function signature, struct, union, enum, and event. This
   part is exact — it's the real interface, not a guess.
2. **Diff.** The two extracted specs are compared field-by-field: added /
   removed / changed functions, structs, unions, enums, and events.
3. **Generate.** The structured diff is handed to the Anthropic API with
   three focused prompts (changelog / migration skeleton / test skeleton),
   or — with `--offline`, or automatically if `ANTHROPIC_API_KEY` isn't set
   — to a deterministic template generator that produces the same three
   files without any network call.

### Storage keys: heuristic, not exact — and why

Soroban's storage API (`env.storage().persistent()/.instance()/.temporary()`)
takes an arbitrary key constructed in Rust code at runtime — it's not part
of the declared interface, so there is no complete, sound way to recover
"the storage schema" from a compiled WASM alone without symbolic execution
or the original source. `soroban-migrate` does a best-effort scan of the
WASM's data segments for short, printable, `Symbol`-charset strings and
diffs that set between builds. This **will** produce false positives (any
other short ASCII string in the binary) and **will** miss real keys (packed
short symbols, computed keys). Every place this heuristic surfaces — CLI
output, the changelog, the migration skeleton — says so explicitly. Treat it
as a prompt for manual review, not ground truth.

## Usage

```sh
# LLM-generated output (requires ANTHROPIC_API_KEY)
export ANTHROPIC_API_KEY=sk-ant-...
soroban-migrate --old old.wasm --new new.wasm --out-dir ./upgrade

# Deterministic, offline, no API key or network needed
soroban-migrate --old old.wasm --new new.wasm --out-dir ./upgrade --offline

# Just want the structured diff (e.g. to feed your own tooling)?
soroban-migrate --old old.wasm --new new.wasm --diff-only
```

Flags:

| Flag | Description |
|---|---|
| `--old <path>` | Old (currently deployed) contract `.wasm` |
| `--new <path>` | New contract `.wasm` |
| `--out-dir <path>` | Output directory (default `./soroban-migrate-out`) |
| `--contract-name <name>` | Used in generated output; defaults to the new file's stem |
| `--offline` | Skip the LLM call, use the deterministic template generator |
| `--model <name>` | Anthropic model to use (ignored in `--offline` mode) |
| `--diff-only` | Print the structured diff as JSON and exit |

## Try it against the included fixtures

```sh
cargo run -- --old fixtures/old_contract.wasm --new fixtures/new_contract.wasm \
  --out-dir /tmp/counter-upgrade --offline --contract-name counter
```

The fixtures are two builds of a small "counter" contract with a deliberate
mix of additive and breaking changes (signature change, removed function,
new function, renamed storage key, new struct/enum/event) — see
[`fixtures/README.md`](fixtures/README.md) for exactly what changed and how
the fixtures were produced.

## How this differs from `soroban-upgrade-safeguard`

`soroban-upgrade-safeguard` and `soroban-migrate` both look at a Soroban
contract upgrade, but they answer different questions and are meant to be
used together, not as alternatives to each other:

- **`soroban-upgrade-safeguard` flags risk.** It's a checker: does this
  upgrade look dangerous, is there a storage-layout change that could
  corrupt live data, is a function signature change likely to break
  existing integrators. Its output is a risk assessment — a reason to stop
  and look closer.
- **`soroban-migrate` generates the artifacts you need once you've decided
  to go ahead.** Given the same two builds, it produces the actual
  changelog entry, the actual migration script skeleton, and the actual
  test stubs you'd otherwise write by hand after reading the diff yourself.
  Its output is a starting point for the PR, not a verdict on whether to
  ship it.

A sensible pipeline: run `soroban-upgrade-safeguard` first to catch anything
alarming, then run `soroban-migrate` to draft the paperwork for the upgrade
you're actually shipping. Neither tool subsumes the other — one assesses,
the other produces.

## Scope (v1)

Single-contract diffs only. Multi-contract / monorepo upgrades (where
several contracts change together and might call each other) are out of
scope for v1 — see [`SETUP.md`](SETUP.md) for planned follow-up work,
including that one.

## Development

```sh
cargo build
cargo test
cargo run -- --old fixtures/old_contract.wasm --new fixtures/new_contract.wasm --offline
```

Regenerating the synthesized `.wasm` fixtures (see
[`fixtures/README.md`](fixtures/README.md) for why they're synthesized
rather than compiled in this repo's own CI):

```sh
cd fixtures/gen && cargo run
```

## License

MIT — see [`LICENSE`](LICENSE).
