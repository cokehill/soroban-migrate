//! Integration test: runs the real extraction + diff pipeline against the
//! fixture WASM files checked into `fixtures/`, and asserts on every
//! category of change they're designed to exercise (see
//! `fixtures/README.md`).

use soroban_migrate::{diff, spec};
use std::path::{Path, PathBuf};

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

#[test]
fn extracts_and_diffs_the_bundled_fixtures() {
    let dir = fixtures_dir();
    let old_path = dir.join("old_contract.wasm");
    let new_path = dir.join("new_contract.wasm");

    assert!(
        old_path.exists(),
        "fixtures/old_contract.wasm missing — run `cd fixtures/gen && cargo run` first"
    );
    assert!(
        new_path.exists(),
        "fixtures/new_contract.wasm missing — run `cd fixtures/gen && cargo run` first"
    );

    let old_spec = spec::extract_from_wasm(&old_path).expect("failed to parse old fixture");
    let new_spec = spec::extract_from_wasm(&new_path).expect("failed to parse new fixture");

    // Sanity on raw extraction.
    assert!(old_spec.functions.contains_key("increment"));
    assert!(old_spec.functions.contains_key("old_get_count"));
    assert!(new_spec.functions.contains_key("reset"));
    assert!(!new_spec.functions.contains_key("old_get_count"));
    assert!(new_spec.structs.contains_key("CounterConfig"));
    assert!(new_spec.enums.contains_key("CounterError"));
    assert!(new_spec.events.contains_key("CounterChanged"));

    let d = diff::compute(&old_spec, &new_spec);

    // Added function.
    assert!(d.functions.added.iter().any(|f| f.name == "reset"));
    // Removed function.
    assert!(d.functions.removed.iter().any(|f| f.name == "old_get_count"));
    // Changed signature.
    assert!(d.functions.changed.iter().any(|c| c.new.name == "increment"
        && c.old.inputs.is_empty()
        && c.new.inputs.len() == 1));
    // Added struct/enum/event.
    assert!(d.structs.added.iter().any(|s| s.name == "CounterConfig"));
    assert!(d.enums.added.iter().any(|e| e.name == "CounterError" && e.is_error));
    assert!(d.events.added.iter().any(|e| e.name == "CounterChanged"));
    // Storage key rename shows up as one added, one removed.
    assert!(d.storage_keys.added.iter().any(|k| k == "COUNTER"));
    assert!(d.storage_keys.removed.iter().any(|k| k == "COUNT"));
    // ADMIN key is unchanged, so it should appear in neither added nor removed.
    assert!(!d.storage_keys.added.iter().any(|k| k == "ADMIN"));
    assert!(!d.storage_keys.removed.iter().any(|k| k == "ADMIN"));

    assert!(d.has_breaking_changes, "this diff should be flagged breaking");
    assert!(!d.is_empty());
}

#[test]
fn offline_templates_render_without_panicking() {
    let dir = fixtures_dir();
    let old_spec = spec::extract_from_wasm(&dir.join("old_contract.wasm")).unwrap();
    let new_spec = spec::extract_from_wasm(&dir.join("new_contract.wasm")).unwrap();
    let d = diff::compute(&old_spec, &new_spec);

    let changelog = soroban_migrate::templates::changelog("counter", &d);
    let migration = soroban_migrate::templates::migration_skeleton("counter", &d);
    let tests = soroban_migrate::templates::test_skeleton("counter", &d);

    assert!(changelog.contains("increment"));
    assert!(migration.contains("COUNTER") || migration.contains("COUNT"));
    assert!(tests.contains("reset"));
}
