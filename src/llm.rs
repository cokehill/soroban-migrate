//! Calls the Anthropic Messages API to turn a [`DiffResult`] into the three
//! human-facing artifacts. Requires `ANTHROPIC_API_KEY` in the environment;
//! callers should fall back to `crate::templates` (see `--offline` in
//! main.rs) when it's absent, so the tool is always usable without a key.

use anyhow::{bail, Context, Result};
use serde_json::json;

use crate::diff::DiffResult;

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const DEFAULT_MODEL: &str = "claude-sonnet-4-6";
const ANTHROPIC_VERSION: &str = "2023-06-01";

pub struct LlmClient {
    api_key: String,
    model: String,
}

impl LlmClient {
    /// Reads the API key from `ANTHROPIC_API_KEY`. Returns `Ok(None)` (not
    /// an error) if it's unset, so callers can cleanly decide to fall back
    /// to offline templates.
    pub fn from_env(model: Option<String>) -> Option<Self> {
        let api_key = std::env::var("ANTHROPIC_API_KEY").ok()?;
        if api_key.trim().is_empty() {
            return None;
        }
        Some(Self {
            api_key,
            model: model.unwrap_or_else(|| DEFAULT_MODEL.to_string()),
        })
    }

    fn complete(&self, system: &str, user: &str) -> Result<String> {
        let body = json!({
            "model": self.model,
            "max_tokens": 4096,
            "system": system,
            "messages": [
                { "role": "user", "content": user }
            ]
        });

        let mut response = ureq::post(API_URL)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", ANTHROPIC_VERSION)
            .header("content-type", "application/json")
            .send_json(&body)
            .context("request to Anthropic API failed (network error or non-2xx status)")?;

        let parsed: serde_json::Value = response
            .body_mut()
            .read_json()
            .context("failed to parse Anthropic API response as JSON")?;

        let text = parsed["content"]
            .as_array()
            .and_then(|blocks| {
                blocks
                    .iter()
                    .find(|b| b["type"] == "text")
                    .and_then(|b| b["text"].as_str())
            })
            .map(str::to_string);

        match text {
            Some(t) => Ok(t),
            None => bail!("Anthropic API response had no text content block: {parsed}"),
        }
    }

    pub fn generate_changelog(&self, contract_name: &str, diff: &DiffResult) -> Result<String> {
        let system = "You are a senior Soroban/Stellar smart contract engineer writing a \
            CHANGELOG.md entry for a contract upgrade. Be precise, factual, and grounded \
            only in the structured diff you're given — never invent functions, fields, or \
            behavior that isn't in the diff. Call out breaking changes prominently. Use \
            Markdown with clear headings. Keep it professional and concise.";
        let user = format!(
            "Contract name: {contract_name}\n\n\
             Here is the structured diff between the old and new contract builds, as JSON:\n\n\
             {}\n\n\
             Write a CHANGELOG.md entry (just the entry, no surrounding commentary) describing \
             this upgrade for downstream integrators and users of the contract.",
            serde_json::to_string_pretty(diff)?
        );
        self.complete(system, &user)
    }

    pub fn generate_migration_skeleton(
        &self,
        contract_name: &str,
        diff: &DiffResult,
    ) -> Result<String> {
        let system = "You are a senior Soroban/Stellar smart contract engineer writing a Rust \
            migration script skeleton using soroban-sdk. Output only valid Rust code (no \
            markdown fences, no commentary outside code comments). Use TODO comments for \
            anything requiring human judgment or values you cannot know from the diff alone \
            (e.g. what a sensible default value is). Do not fabricate storage APIs that don't \
            exist in soroban-sdk. Ground every generated step in the structured diff provided \
            — do not invent storage keys, fields, or functions beyond what's in it.";
        let user = format!(
            "Contract name: {contract_name}\n\n\
             Structured diff (JSON):\n\n{}\n\n\
             Generate a Rust migration script skeleton (a struct with a `migrate` function, \
             callable once by an admin after upgrade) that addresses every storage-shape-relevant \
             change in this diff: added/removed storage keys (heuristically detected — say so in \
             a comment), and any changed structs/enums/unions that could affect how stored values \
             are encoded. Include a doc comment at the top explaining this is a generated \
             starting point requiring review, not a ready-to-run migration.",
            serde_json::to_string_pretty(diff)?
        );
        self.complete(system, &user)
    }

    pub fn generate_test_skeleton(&self, contract_name: &str, diff: &DiffResult) -> Result<String> {
        let system = "You are a senior Soroban/Stellar smart contract engineer writing a Rust \
            test file skeleton using soroban-sdk's testutils. Output only valid Rust code (no \
            markdown fences, no commentary outside code comments). Every test should target a \
            *specific* change from the structured diff provided — do not write generic \
            boilerplate tests, and do not invent functions or types that aren't in the diff. Use \
            `todo!()` or clear TODO comments for assertion bodies that require contract-specific \
            knowledge you don't have.";
        let user = format!(
            "Contract name: {contract_name}\n\n\
             Structured diff (JSON):\n\n{}\n\n\
             Generate a Rust test file skeleton (using soroban-sdk testutils conventions, e.g. \
             `Env::default()`, `Address::generate`, contract registration) with one test stub \
             per meaningfully-changed item in the diff: newly added functions, changed function \
             signatures, removed functions, and any changed structs/enums/unions/events. Skip \
             categories with no changes.",
            serde_json::to_string_pretty(diff)?
        );
        self.complete(system, &user)
    }
}
