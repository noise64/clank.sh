//! CLI integration tests for clank.sh.
//!
//! Tests are driven by YAML goldenfile specifications in `specs/`. Each `.yaml`
//! file describes one test case: stdin to feed the shell, expected stdout/stderr,
//! and expected exit code. Adding a new spec file automatically registers a new
//! test — no Rust code changes required.

test_r::enable!();

use std::{
    io::Write as _,
    path::PathBuf,
    process::{Command, Stdio},
    sync::Arc,
};

use serde::Deserialize;
use test_r::test_gen;
use test_r_core::internal::{DependencyView, DynamicTestRegistration, TestProperties};

/// A single CLI test specification, deserialised from a YAML goldenfile.
#[derive(Debug, Clone, Deserialize)]
struct CliSpec {
    /// Unique test name — used as the test-r test name.
    name: String,
    /// Optional human-readable description.
    #[serde(default)]
    description: String,
    /// Input fed to the shell's stdin.
    stdin: String,
    /// Expected stdout (exact match).
    expected_stdout: String,
    /// Expected stderr (exact match; default empty).
    #[serde(default)]
    expected_stderr: String,
    /// Expected exit code (default 0).
    #[serde(default)]
    expected_exit_code: i32,
}

/// Return the path to the `specs/` directory, resolved from `CARGO_MANIFEST_DIR`.
fn specs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("specs")
}

/// Load all `*.yaml` files from the specs directory and deserialise them.
fn load_specs() -> Vec<CliSpec> {
    let dir = specs_dir();
    let entries = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("failed to read specs directory {}: {e}", dir.display()));

    let mut specs = Vec::new();
    for entry in entries {
        let entry = entry.expect("failed to read directory entry");
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("yaml") {
            continue;
        }
        let content = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        let spec: CliSpec = serde_yaml::from_str(&content)
            .unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()));
        specs.push(spec);
    }
    specs
}

/// Convert a human-readable test name to Rust-style `snake_case`.
///
/// Spaces and hyphens become underscores; all characters are lowercased;
/// runs of non-alphanumeric characters are collapsed to a single underscore.
fn to_snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_underscore = false;
    for ch in name.chars() {
        if ch.is_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore {
            out.push('_');
            prev_underscore = true;
        }
    }
    // Trim leading/trailing underscores that may arise from edge-case names.
    out.trim_matches('_').to_string()
}

/// Dynamically register one test-r test per YAML spec file.
#[test_gen]
fn register_cli_tests(r: &mut DynamicTestRegistration) {
    for spec in load_specs() {
        let name = to_snake_case(&spec.name);
        r.add_sync_test(
            name,
            TestProperties::integration_test(),
            None,
            move |_deps: Arc<dyn DependencyView + Send + Sync>| {
                run_spec(spec.clone());
            },
        );
    }
}

/// Invoke the `clank` binary, feed it `spec.stdin`, and assert the outputs.
#[allow(clippy::needless_pass_by_value)] // spec fields are consumed; clippy pedantic false positive
fn run_spec(spec: CliSpec) {
    let binary = env!("CARGO_BIN_EXE_clank");
    let mut child = Command::new(binary)
        // Suppress the interactive prompt so stdout contains only command output.
        .env("PS1", "")
        .env("PS2", "")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("failed to spawn clank binary at {binary}: {e}"));

    // Write stdin then close the pipe so the shell sees EOF.
    child
        .stdin
        .take()
        .expect("stdin pipe missing")
        .write_all(spec.stdin.as_bytes())
        .expect("failed to write stdin");

    let output = child
        .wait_with_output()
        .expect("failed to wait for clank process");

    let actual_stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let actual_stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let actual_exit = output.status.code().unwrap_or(-1);

    let mut failures: Vec<String> = Vec::new();

    if actual_stdout != spec.expected_stdout {
        failures.push(format!(
            "stdout mismatch:\n  expected: {:?}\n  actual:   {:?}",
            spec.expected_stdout, actual_stdout
        ));
    }

    if actual_stderr != spec.expected_stderr {
        failures.push(format!(
            "stderr mismatch:\n  expected: {:?}\n  actual:   {:?}",
            spec.expected_stderr, actual_stderr
        ));
    }

    if actual_exit != spec.expected_exit_code {
        failures.push(format!(
            "exit code mismatch:\n  expected: {}\n  actual:   {}",
            spec.expected_exit_code, actual_exit
        ));
    }

    if !failures.is_empty() {
        let desc = if spec.description.is_empty() {
            String::new()
        } else {
            format!(" ({})", spec.description)
        };
        panic!(
            "test {:?} failed{desc}:\n{}",
            spec.name,
            failures.join("\n")
        );
    }
}
