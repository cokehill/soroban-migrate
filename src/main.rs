use anyhow::{Context, Result};
use clap::Parser;
use std::path::PathBuf;

use soroban_migrate::{diff, llm::LlmClient, spec, templates};

/// Compare two Soroban contract WASM builds and generate upgrade artifacts:
/// a CHANGELOG.md entry, a Rust migration script skeleton, and a Rust test
/// file skeleton targeting exactly what changed.
#[derive(Parser, Debug)]
#[command(name = "soroban-migrate", version, about)]
struct Cli {
    /// Path to the old (currently deployed) contract .wasm build.
    #[arg(long)]
    old: PathBuf,

    /// Path to the new contract .wasm build.
    #[arg(long)]
    new: PathBuf,

    /// Directory to write CHANGELOG.md, migration.rs, and tests.rs into.
    #[arg(long, default_value = "./soroban-migrate-out")]
    out_dir: PathBuf,

    /// Human-readable contract name, used in generated output. Defaults to
    /// the new WASM file's stem.
    #[arg(long)]
    contract_name: Option<String>,

    /// Skip the LLM call entirely and use the deterministic template
    /// generator instead. Also used automatically if ANTHROPIC_API_KEY is
    /// unset.
    #[arg(long)]
    offline: bool,

    /// Anthropic model to use for generation (ignored in --offline mode).
    #[arg(long)]
    model: Option<String>,

    /// Print the structured diff as JSON to stdout and exit, without
    /// generating any output files.
    #[arg(long)]
    diff_only: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let old_spec = spec::extract_from_wasm(&cli.old)
        .with_context(|| format!("extracting spec from old build: {}", cli.old.display()))?;
    let new_spec = spec::extract_from_wasm(&cli.new)
        .with_context(|| format!("extracting spec from new build: {}", cli.new.display()))?;

    let diff_result = diff::compute(&old_spec, &new_spec);

    if cli.diff_only {
        println!("{}", serde_json::to_string_pretty(&diff_result)?);
        return Ok(());
    }

    if diff_result.is_empty() {
        println!(
            "No interface or detected storage-key changes found between {} and {}.",
            cli.old.display(),
            cli.new.display()
        );
        return Ok(());
    }

    let contract_name = cli.contract_name.unwrap_or_else(|| {
        cli.new
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "contract".to_string())
    });

    let client = if cli.offline {
        None
    } else {
        LlmClient::from_env(cli.model)
    };

    let (changelog, migration, tests) = match &client {
        Some(client) => {
            eprintln!("Generating output via Anthropic API...");
            let changelog = client
                .generate_changelog(&contract_name, &diff_result)
                .context("generating changelog via LLM")?;
            let migration = client
                .generate_migration_skeleton(&contract_name, &diff_result)
                .context("generating migration skeleton via LLM")?;
            let tests = client
                .generate_test_skeleton(&contract_name, &diff_result)
                .context("generating test skeleton via LLM")?;
            (changelog, migration, tests)
        }
        None => {
            eprintln!(
                "No ANTHROPIC_API_KEY set (or --offline passed) -- using offline template \
                 generator. Output will be plainer than the LLM path but fully functional."
            );
            (
                templates::changelog(&contract_name, &diff_result),
                templates::migration_skeleton(&contract_name, &diff_result),
                templates::test_skeleton(&contract_name, &diff_result),
            )
        }
    };

    std::fs::create_dir_all(&cli.out_dir)
        .with_context(|| format!("creating output directory {}", cli.out_dir.display()))?;

    let changelog_path = cli.out_dir.join("CHANGELOG.md");
    let migration_path = cli.out_dir.join("migration.rs");
    let tests_path = cli.out_dir.join("tests.rs");
    let diff_path = cli.out_dir.join("diff.json");

    std::fs::write(&changelog_path, changelog)?;
    std::fs::write(&migration_path, migration)?;
    std::fs::write(&tests_path, tests)?;
    std::fs::write(&diff_path, serde_json::to_string_pretty(&diff_result)?)?;

    println!("Wrote:");
    println!("  {}", changelog_path.display());
    println!("  {}", migration_path.display());
    println!("  {}", tests_path.display());
    println!("  {}  (structured diff, for tooling/CI)", diff_path.display());

    if diff_result.has_breaking_changes {
        println!("\nNote: this diff includes breaking interface changes. Review generated output carefully.");
    }
    if diff_result.storage_keys.has_changes {
        println!(
            "Note: storage key changes were detected heuristically (best-effort, not exhaustive)."
        );
    }

    Ok(())
}
