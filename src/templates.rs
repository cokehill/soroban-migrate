//! Deterministic, template-based generation of the three output artifacts
//! directly from a [`DiffResult`], with no LLM call involved.
//!
//! This is what `--offline` uses, and it's also what CI uses (see
//! `.github/workflows/ci.yml`) so the pipeline can be verified end-to-end
//! without an `ANTHROPIC_API_KEY` secret. Output is plainer than the LLM
//! path but structurally identical (same three files), so both paths get
//! exercised by the same fixtures.

use crate::diff::DiffResult;

pub fn changelog(contract_name: &str, diff: &DiffResult) -> String {
    let mut s = String::new();
    s.push_str(&format!("## {contract_name} upgrade\n\n"));

    if diff.has_breaking_changes {
        s.push_str("**This upgrade contains breaking changes.** Review carefully before deploying.\n\n");
    }

    if !diff.functions.added.is_empty() {
        s.push_str("### Added functions\n");
        for f in &diff.functions.added {
            s.push_str(&format!("- `{}`\n", render_fn_sig(f)));
        }
        s.push('\n');
    }
    if !diff.functions.removed.is_empty() {
        s.push_str("### Removed functions\n");
        for f in &diff.functions.removed {
            s.push_str(&format!("- `{}`\n", render_fn_sig(f)));
        }
        s.push('\n');
    }
    if !diff.functions.changed.is_empty() {
        s.push_str("### Changed function signatures\n");
        for c in &diff.functions.changed {
            s.push_str(&format!(
                "- `{}` → `{}`\n",
                render_fn_sig(&c.old),
                render_fn_sig(&c.new)
            ));
        }
        s.push('\n');
    }

    if !diff.structs.added.is_empty()
        || !diff.structs.removed.is_empty()
        || !diff.structs.changed.is_empty()
    {
        s.push_str("### Struct changes\n");
        for x in &diff.structs.added {
            s.push_str(&format!("- Added struct `{}`\n", x.name));
        }
        for x in &diff.structs.removed {
            s.push_str(&format!("- Removed struct `{}`\n", x.name));
        }
        for c in &diff.structs.changed {
            s.push_str(&format!("- Changed struct `{}` (fields differ)\n", c.new.name));
        }
        s.push('\n');
    }

    if !diff.unions.added.is_empty() || !diff.unions.removed.is_empty() || !diff.unions.changed.is_empty()
    {
        s.push_str("### Union changes\n");
        for x in &diff.unions.added {
            s.push_str(&format!("- Added union `{}`\n", x.name));
        }
        for x in &diff.unions.removed {
            s.push_str(&format!("- Removed union `{}`\n", x.name));
        }
        for c in &diff.unions.changed {
            s.push_str(&format!("- Changed union `{}` (cases differ)\n", c.new.name));
        }
        s.push('\n');
    }

    if !diff.enums.added.is_empty() || !diff.enums.removed.is_empty() || !diff.enums.changed.is_empty() {
        s.push_str("### Enum changes\n");
        for x in &diff.enums.added {
            s.push_str(&format!("- Added enum `{}`\n", x.name));
        }
        for x in &diff.enums.removed {
            s.push_str(&format!("- Removed enum `{}`\n", x.name));
        }
        for c in &diff.enums.changed {
            s.push_str(&format!(
                "- Changed enum `{}` (variants or discriminants differ)\n",
                c.new.name
            ));
        }
        s.push('\n');
    }

    if !diff.events.added.is_empty() || !diff.events.removed.is_empty() || !diff.events.changed.is_empty() {
        s.push_str("### Event changes\n");
        for x in &diff.events.added {
            s.push_str(&format!("- Added event `{}`\n", x.name));
        }
        for x in &diff.events.removed {
            s.push_str(&format!("- Removed event `{}`\n", x.name));
        }
        for c in &diff.events.changed {
            s.push_str(&format!("- Changed event `{}` (params differ)\n", c.new.name));
        }
        s.push('\n');
    }

    if diff.storage_keys.has_changes {
        s.push_str("### Storage keys (heuristically detected)\n");
        for k in &diff.storage_keys.added {
            s.push_str(&format!("- Possibly added key `{k}`\n"));
        }
        for k in &diff.storage_keys.removed {
            s.push_str(&format!("- Possibly removed key `{k}`\n"));
        }
        s.push_str(&format!("\n_{}_\n\n", diff.storage_keys.heuristic_disclaimer));
    }

    if diff.is_empty() {
        s.push_str("No interface or detected storage-key changes between these two builds.\n");
    }

    s
}

fn render_fn_sig(f: &crate::model::FunctionSpec) -> String {
    let inputs: Vec<String> = f
        .inputs
        .iter()
        .map(|(n, t)| format!("{n}: {t}"))
        .collect();
    let outputs = if f.outputs.is_empty() {
        String::new()
    } else {
        format!(" -> {}", f.outputs.join(", "))
    };
    format!("fn {}({}){}", f.name, inputs.join(", "), outputs)
}

pub fn migration_skeleton(contract_name: &str, diff: &DiffResult) -> String {
    let mut s = String::new();
    s.push_str("//! Auto-generated migration skeleton — soroban-migrate (offline/template mode).\n");
    s.push_str(&format!(
        "//! Contract: {contract_name}. Fill in the TODOs before running against real storage.\n"
    ));
    s.push_str("//! This is a starting point, not a ready-to-run migration: review every TODO,\n");
    s.push_str("//! especially anything derived from the heuristic storage-key scan.\n\n");
    s.push_str("use soroban_sdk::{contractimpl, Env, Symbol};\n\n");
    s.push_str("pub struct MigrationV0ToV1;\n\n");
    s.push_str("#[contractimpl]\n");
    s.push_str("impl MigrationV0ToV1 {\n");
    s.push_str("    /// Run once, by an authorized admin, after deploying the new WASM and\n");
    s.push_str("    /// before opening the contract back up to normal calls.\n");
    s.push_str("    pub fn migrate(env: Env) {\n");

    if diff.storage_keys.has_changes {
        for k in &diff.storage_keys.added {
            s.push_str(&format!(
                "        // TODO: initialize newly-observed key `{k}` with its default value.\n        // let key = Symbol::new(&env, \"{k}\");\n        // env.storage().persistent().set(&key, &default_value);\n\n"
            ));
        }
        for k in &diff.storage_keys.removed {
            s.push_str(&format!(
                "        // TODO: decide whether to clean up key `{k}` (now unused) or leave it in place.\n        // let key = Symbol::new(&env, \"{k}\");\n        // env.storage().persistent().remove(&key);\n\n"
            ));
        }
    }

    for c in &diff.structs.changed {
        s.push_str(&format!(
            "        // TODO: struct `{}` changed shape — if any instances of it are stored,\n        // read the old encoding, map it to the new fields, and write it back.\n\n",
            c.new.name
        ));
    }
    for c in &diff.enums.changed {
        s.push_str(&format!(
            "        // TODO: enum `{}` changed variants/discriminants — if stored values use\n        // this enum, re-encode any persisted instances under the new definition.\n\n",
            c.new.name
        ));
    }
    for c in &diff.unions.changed {
        s.push_str(&format!(
            "        // TODO: union `{}` changed cases — same as above, re-encode any stored values.\n\n",
            c.new.name
        ));
    }

    if !diff.storage_keys.has_changes
        && diff.structs.changed.is_empty()
        && diff.enums.changed.is_empty()
        && diff.unions.changed.is_empty()
    {
        s.push_str("        // No storage-shape changes detected — this migration may be a no-op.\n        // Double check manually: the storage-key scan is heuristic and can miss things.\n");
    }

    s.push_str("    }\n");
    s.push_str("}\n\n");
    s.push_str("#[cfg(test)]\nmod test {\n    use super::*;\n    use soroban_sdk::Env;\n\n    #[test]\n    fn migrate_runs_without_panicking() {\n        let env = Env::default();\n        env.as_contract(&env.register(MigrationV0ToV1, ()), || {\n            MigrationV0ToV1::migrate(env.clone());\n        });\n    }\n}\n");
    s
}

pub fn test_skeleton(contract_name: &str, diff: &DiffResult) -> String {
    let mut s = String::new();
    s.push_str("//! Auto-generated test skeleton — soroban-migrate (offline/template mode).\n");
    s.push_str(&format!(
        "//! Targets the specific changes detected between the two {contract_name} builds.\n"
    ));
    s.push_str("//! Replace `todo!()` bodies with real assertions against your contract client.\n\n");
    s.push_str("#![cfg(test)]\n\n");
    s.push_str("use soroban_sdk::{testutils::Address as _, Address, Env};\n\n");

    for f in diff.functions.added.iter() {
        s.push_str(&format!(
            "#[test]\nfn test_new_function_{}() {{\n    let env = Env::default();\n    let _admin = Address::generate(&env);\n    // TODO: instantiate the contract client and call `{}`, asserting expected behavior.\n    todo!(\"exercise the new function `{}`\");\n}}\n\n",
            f.name, f.name, f.name
        ));
    }
    for c in diff.functions.changed.iter() {
        s.push_str(&format!(
            "#[test]\nfn test_changed_signature_{}() {{\n    let env = Env::default();\n    // Signature changed from `{}` to `{}`.\n    // TODO: verify old callers are (or are deliberately not) still compatible,\n    // and that the new parameters/return type behave as expected.\n    todo!(\"exercise changed function `{}`\");\n}}\n\n",
            c.new.name,
            render_fn_sig(&c.old),
            render_fn_sig(&c.new),
            c.new.name
        ));
    }
    for f in diff.functions.removed.iter() {
        s.push_str(&format!(
            "#[test]\nfn test_removed_function_{}_is_gone() {{\n    // `{}` was removed in the new build.\n    // TODO: if this needs a compatibility shim, test it here; otherwise this\n    // is a reminder to check nothing else in your codebase still calls it.\n    todo!(\"confirm removal of `{}` is intentional and handled\");\n}}\n\n",
            f.name, f.name, f.name
        ));
    }
    for c in diff.structs.changed.iter() {
        s.push_str(&format!(
            "#[test]\nfn test_struct_shape_change_{}() {{\n    // Struct `{}` fields changed.\n    // TODO: round-trip a value of this type through storage (or through a\n    // contract call that uses it) and assert on the new shape.\n    todo!(\"exercise changed struct `{}`\");\n}}\n\n",
            c.new.name.to_lowercase(),
            c.new.name,
            c.new.name
        ));
    }
    for c in diff.enums.changed.iter() {
        s.push_str(&format!(
            "#[test]\nfn test_enum_change_{}() {{\n    // Enum `{}` variants/discriminants changed.\n    // TODO: assert each variant round-trips correctly, and that any value\n    // migrated from the old encoding lands on the right new variant.\n    todo!(\"exercise changed enum `{}`\");\n}}\n\n",
            c.new.name.to_lowercase(),
            c.new.name,
            c.new.name
        ));
    }
    for c in diff.events.changed.iter() {
        s.push_str(&format!(
            "#[test]\nfn test_event_change_{}() {{\n    // Event `{}` params changed.\n    // TODO: trigger the emitting call and assert on the new event topics/data.\n    todo!(\"exercise changed event `{}`\");\n}}\n\n",
            c.new.name.to_lowercase(),
            c.new.name,
            c.new.name
        ));
    }
    if diff.storage_keys.has_changes {
        s.push_str("#[test]\nfn test_storage_key_changes() {\n    // Heuristically-detected storage key differences were found — see the\n    // migration skeleton. TODO: verify pre- and post-migration storage state\n    // for each affected key.\n    todo!(\"exercise storage key changes surfaced by the migration\");\n}\n\n");
    }

    if diff.is_empty() {
        s.push_str("// No changes detected between these two builds — nothing to test here.\n");
    }

    s
}
