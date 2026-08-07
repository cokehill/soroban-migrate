# SETUP.md

Submission notes for the Drips Wave Stellar Program
(https://drips.network/wave/stellar), and the backlog of scoped follow-up
issues for anyone picking this project up.

## What's in this repo

- Working MVP: `soroban-migrate` CLI (`cargo run -- --old ... --new ...`),
  tested against two real (see below) sample WASM builds included in
  `fixtures/`.
- `README.md` — what it does, how it differs from
  `soroban-upgrade-safeguard`, usage.
- `fixtures/README.md` — explains exactly how the sample builds were
  produced and their honest limitations.
- `LICENSE` — MIT.
- `.github/workflows/ci.yml` — runs `cargo build`, `cargo test`, and the
  tool itself against the fixtures on every push/PR, in `--offline` mode so
  no API key/secret is required for CI to pass.
- This file — the 5+ scoped issues below, ready to paste into GitHub Issues.

## Verifying the MVP locally

```sh
cargo build
cargo test
cargo run -- --old fixtures/old_contract.wasm --new fixtures/new_contract.wasm \
  --out-dir /tmp/out --offline --contract-name counter
cat /tmp/out/CHANGELOG.md
```

## Scoped issues for expansion

Each of these is independently scoped, has a clear acceptance criterion, and
doesn't require the others to land first.

### 1. Detect breaking changes in event schemas more precisely

**Problem:** today, any change to an event's params/prefix_topics/data
format is reported as a single "changed" entry with no detail on *what*
about it changed or whether it's actually breaking (e.g. adding an optional
trailing param vs. reordering existing ones).

**Scope:** extend `src/diff.rs`'s `EventDiff` to report field-level
sub-changes (added/removed/reordered params, data format change) and a
`likely_breaking: bool` on each changed event, using the same reasoning
`FunctionDiff` could use for signature compatibility. Update
`src/templates.rs` and the LLM prompts in `src/llm.rs` to surface the
detail.

**Acceptance criteria:** a fixture pair with an event that only *adds* a
trailing param is reported as non-breaking; one that removes or reorders a
param is reported as breaking, with the specific param named in
`CHANGELOG.md`.

### 2. Support batch migration scripts for multiple contracts

**Problem:** v1 is explicitly single-contract only (see README "Scope").
Real deployments often upgrade several interdependent contracts in one
release.

**Scope:** a new `soroban-migrate batch` subcommand taking a manifest file
(e.g. TOML: list of `{name, old, new}` triples), running the existing
diff/generate pipeline for each, and additionally generating one top-level
migration script that sequences the individual per-contract migrations (with
TODOs for cross-contract ordering concerns, since that requires domain
knowledge this tool can't infer).

**Acceptance criteria:** running `soroban-migrate batch --manifest
contracts.toml --out-dir ./upgrade` against a manifest listing 2+ contract
pairs produces one `CHANGELOG.md` per contract plus one top-level
`migration.rs` that calls each contract's migration in manifest order.

### 3. Add a `--dry-run` mode

**Problem:** there's currently no way to preview what would be generated
(and whether the LLM call would succeed) without writing files to disk.

**Scope:** add `--dry-run` to the CLI. In dry-run mode, `soroban-migrate`
performs extraction, diffing, and generation exactly as normal, but prints
the three generated files to stdout (clearly delimited) instead of writing
`--out-dir`, and exits non-zero if generation would fail (e.g. missing API
key when `--offline` wasn't passed and no key is set — today this already
falls back silently to templates; dry-run should make that fallback visible
in the output header).

**Acceptance criteria:** `soroban-migrate --dry-run --old ... --new ...`
prints all three artifacts to stdout, creates no files, and its exit code
reflects whether generation succeeded.

### 4. Generate migrations for enum variant changes (not just added/removed variants)

**Problem:** `src/diff.rs` currently treats an enum as "changed" if its case
list differs at all, but doesn't distinguish *added* variants (usually safe)
from *removed* variants or *renumbered discriminants* (usually needs a data
migration for any stored values using the old encoding) from *renamed*
variants at the same discriminant (semantically a rename, not a
structural change).

**Scope:** extend `EnumDiff`/`EnumSpec` comparison to classify each
differing case (added / removed / renamed-same-value / value-changed), and
have `src/templates.rs`'s `migration_skeleton` generate a specific
`match old_variant { ... }` re-encoding stub for enums with
value-changed or removed variants, instead of today's generic "re-encode any
persisted instances" TODO comment.

**Acceptance criteria:** a fixture enum change that only renumbers one
variant's discriminant produces a migration skeleton with a `match` arm
naming that specific variant and its old → new value.

### 5. Detect removed functions still referenced elsewhere in the codebase

**Problem:** `soroban-migrate` only sees the two WASM builds — it has no
visibility into whether a removed function is still called from other
contracts, off-chain clients, or SDK bindings in the same repo/workspace.

**Scope:** add an opt-in `--check-references <path>` flag that, when a
function is detected as removed, greps the given path (a source tree — the
caller's monorepo, SDK bindings, etc.) for the function's symbol name and
reports any hits as warnings in both CLI output and `CHANGELOG.md`, under a
clearly-labeled "possible dangling references (heuristic text search, not a
real call-graph analysis)" section — consistent with how this tool already
labels its storage-key heuristic.

**Acceptance criteria:** running with `--check-references .` against a repo
that has a plain-text call to a removed function's name shows a warning
listing the matching file and line; running against a repo with no such
reference shows no warning.

## Explicitly out of scope for v1

- Multi-contract/monorepo diffs (tracked as issue #2 above for follow-up).
- Any execution of contract WASM (this tool only reads static sections —
  extending it to symbolically execute code for exact storage-key recovery
  would be a much larger, separate effort).
- Anything requiring a live RPC connection to a Soroban network — this is a
  purely offline, build-artifact-in / files-out tool.
