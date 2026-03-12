//! CLI integration tests for clank.sh.
//!
//! Tests are driven by YAML goldenfile specifications in `specs/`. Each `.yaml`
//! file describes one test case: stdin to feed the shell, expected stdout/stderr,
//! and expected exit code. Adding a new spec file automatically registers a new
//! test — no Rust code changes required.
//!
//! Each spec is run against every registered [`CliRunner`] (currently `native`
//! and `wasm`). Per-runner field overrides in the spec's `targets` map are
//! merged before assertions. Specs may opt in/out of specific runners via
//! `only` and `skip` fields.
//!
//! To add a new runner (e.g. Golem), implement [`CliRunner`] and register it in
//! [`all_runners`]. No spec format changes are required.

test_r::enable!();

use std::{
    collections::HashMap,
    io::Write as _,
    path::PathBuf,
    process::{Command, Stdio},
    sync::Arc,
};

use serde::Deserialize;
use test_r::test_gen;
use test_r_core::internal::{DependencyView, DynamicTestRegistration, TestProperties};

// ---------------------------------------------------------------------------
// Spec format
// ---------------------------------------------------------------------------

/// A single CLI test specification, deserialised from a YAML goldenfile.
#[derive(Debug, Clone, Deserialize)]
struct CliSpec {
    /// Unique test name — used as the base for test-r test names.
    name: String,
    /// Optional human-readable description.
    #[serde(default)]
    description: String,
    /// Command-line arguments passed to the shell binary before any stdin.
    /// Use this for flags like `--version` and `--help` that exit before the REPL.
    #[serde(default)]
    args: Vec<String>,
    /// Input fed to the shell's stdin (may be empty for flag-only specs).
    #[serde(default)]
    stdin: String,
    /// Default expected stdout (exact match).
    #[serde(default)]
    expected_stdout: String,
    /// Default expected stderr (exact match; default empty).
    #[serde(default)]
    expected_stderr: String,
    /// Default expected exit code (default 0).
    #[serde(default)]
    expected_exit_code: i32,
    /// Per-target field overrides. Keys are runner IDs (e.g. `"native"`, `"wasm"`).
    #[serde(default)]
    targets: HashMap<String, TargetOverrides>,
    /// If non-empty, only run this spec on the listed runner IDs.
    #[serde(default)]
    only: Vec<String>,
    /// If non-empty, skip this spec on the listed runner IDs.
    #[serde(default)]
    skip: Vec<String>,
}

/// Per-target field overrides. All fields are optional; missing fields fall
/// back to the base spec values.
#[derive(Debug, Clone, Deserialize, Default)]
#[allow(clippy::struct_field_names)] // `expected_` prefix is intentional and clear
struct TargetOverrides {
    expected_stdout: Option<String>,
    expected_stderr: Option<String>,
    expected_exit_code: Option<i32>,
}

/// Resolved expectations for a specific runner after merging overrides.
#[derive(Debug, Clone)]
struct ResolvedSpec {
    name: String,
    description: String,
    args: Vec<String>,
    stdin: String,
    expected_stdout: String,
    expected_stderr: String,
    expected_exit_code: i32,
}

impl CliSpec {
    /// Returns `true` if this spec should run on the given runner.
    fn applies_to(&self, runner_id: &str) -> bool {
        if !self.only.is_empty() && !self.only.iter().any(|id| id == runner_id) {
            return false;
        }
        if self.skip.iter().any(|id| id == runner_id) {
            return false;
        }
        true
    }

    /// Merge base fields with any per-target overrides for the given runner.
    fn resolve(&self, runner_id: &str) -> ResolvedSpec {
        let overrides = self.targets.get(runner_id).cloned().unwrap_or_default();
        ResolvedSpec {
            name: self.name.clone(),
            description: self.description.clone(),
            args: self.args.clone(),
            stdin: self.stdin.clone(),
            expected_stdout: overrides
                .expected_stdout
                .unwrap_or_else(|| self.expected_stdout.clone()),
            expected_stderr: overrides
                .expected_stderr
                .unwrap_or_else(|| self.expected_stderr.clone()),
            expected_exit_code: overrides
                .expected_exit_code
                .unwrap_or(self.expected_exit_code),
        }
    }
}

// ---------------------------------------------------------------------------
// Runner abstraction
// ---------------------------------------------------------------------------

/// A backend that can execute a clank REPL session and return its outputs.
trait CliRunner: Send + Sync {
    /// Short identifier used in test names and spec `targets`/`only`/`skip`.
    fn id(&self) -> &'static str;

    /// Returns `false` when the runner is unavailable in the current environment.
    ///
    /// Tests for unavailable runners are skipped rather than failed.
    fn is_available(&self) -> bool;

    /// Execute the shell with the given stdin and return `(stdout, stderr, exit_code)`.
    fn run(&self, spec: &ResolvedSpec) -> (String, String, i32);
}

// ---------------------------------------------------------------------------
// Native runner
// ---------------------------------------------------------------------------

struct NativeRunner;

impl CliRunner for NativeRunner {
    fn id(&self) -> &'static str {
        "native"
    }

    fn is_available(&self) -> bool {
        std::path::Path::new(env!("CARGO_BIN_EXE_clank")).exists()
    }

    fn run(&self, spec: &ResolvedSpec) -> (String, String, i32) {
        let binary = env!("CARGO_BIN_EXE_clank");
        let mut child = Command::new(binary)
            .args(&spec.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("failed to spawn native clank binary: {e}"));

        child
            .stdin
            .take()
            .expect("stdin pipe missing")
            .write_all(spec.stdin.as_bytes())
            .expect("failed to write stdin");

        let output = child
            .wait_with_output()
            .expect("failed to wait for clank process");

        (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            output.status.code().unwrap_or(-1),
        )
    }
}

// ---------------------------------------------------------------------------
// WASM runner (wasmtime)
// ---------------------------------------------------------------------------

struct WasmRunner;

impl CliRunner for WasmRunner {
    fn id(&self) -> &'static str {
        "wasm"
    }

    fn is_available(&self) -> bool {
        // Require both wasmtime in PATH and the WASM binary to exist.
        Command::new("wasmtime")
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
            && std::path::Path::new(env!("CARGO_WASM_clank")).exists()
    }

    fn run(&self, spec: &ResolvedSpec) -> (String, String, i32) {
        let wasm_binary = env!("CARGO_WASM_clank");
        let mut child = Command::new("wasmtime")
            .arg("run")
            .arg(wasm_binary)
            .args(&spec.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("failed to spawn wasmtime: {e}"));

        child
            .stdin
            .take()
            .expect("stdin pipe missing")
            .write_all(spec.stdin.as_bytes())
            .expect("failed to write stdin");

        let output = child
            .wait_with_output()
            .expect("failed to wait for wasmtime process");

        (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            output.status.code().unwrap_or(-1),
        )
    }
}

// ---------------------------------------------------------------------------
// Runner registry
// ---------------------------------------------------------------------------

/// All registered runners. To add a new runner (e.g. Golem), add it here.
fn all_runners() -> Vec<Box<dyn CliRunner>> {
    vec![Box::new(NativeRunner), Box::new(WasmRunner)]
}

// ---------------------------------------------------------------------------
// Spec discovery
// ---------------------------------------------------------------------------

/// Return the path to the `specs/` directory.
fn specs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("specs")
}

/// Load all `*.yaml` files from the specs directory.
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

// ---------------------------------------------------------------------------
// Test registration
// ---------------------------------------------------------------------------

/// Convert a human-readable name to Rust-style `snake_case`.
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
    out.trim_matches('_').to_string()
}

/// Dynamically register one test per spec per runner.
///
/// Test names follow the pattern `<snake_name>_<runner_id>`, e.g.
/// `echo_hello_native`, `echo_hello_wasm`.
#[test_gen]
fn register_cli_tests(r: &mut DynamicTestRegistration) {
    for spec in load_specs() {
        for runner in all_runners() {
            let runner_id = runner.id().to_string();
            if !spec.applies_to(&runner_id) {
                continue;
            }
            let resolved = spec.resolve(&runner_id);
            let test_name = format!("{}_{}", to_snake_case(&spec.name), runner_id);
            let available = runner.is_available();

            // Reconstruct the runner inside the closure by ID — Box<dyn CliRunner> is
            // not Clone, so we cannot move it directly. The ID string is Copy-able.
            r.add_sync_test(
                test_name,
                TestProperties::integration_test(),
                None,
                move |_deps: Arc<dyn DependencyView + Send + Sync>| {
                    let runner = make_runner(&runner_id);
                    if !available {
                        // Runner not available in this environment — skip gracefully.
                        eprintln!("skipping: runner '{}' not available", runner.id());
                        return;
                    }
                    run_spec(&*runner, &resolved);
                },
            );
        }
    }
}

/// Construct a runner by ID. Must stay in sync with [`all_runners`].
fn make_runner(id: &str) -> Box<dyn CliRunner> {
    match id {
        "native" => Box::new(NativeRunner),
        "wasm" => Box::new(WasmRunner),
        other => panic!("unknown runner id: {other}"),
    }
}

// ---------------------------------------------------------------------------
// Spec execution and assertion
// ---------------------------------------------------------------------------

/// Execute a spec against a runner and assert all outputs match.
fn run_spec(runner: &dyn CliRunner, spec: &ResolvedSpec) {
    let (actual_stdout, actual_stderr, actual_exit) = runner.run(spec);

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
            "test {:?}{desc} failed:\n{}",
            spec.name,
            failures.join("\n")
        );
    }
}
