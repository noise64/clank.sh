//! Integration tests for the `clank` CLI argument parser.
//!
//! Tests the `Cli` struct parsed via `clap` without spawning a subprocess.
//! This target is native-only; the WASM entry point has no CLI arguments.

test_r::enable!();

#[cfg(not(target_arch = "wasm32"))]
mod cli_tests {
    use clank::cli::Cli;
    use clap::{CommandFactory as _, Parser as _};
    use test_r::test;

    #[test]
    fn parses_no_args() {
        let result = Cli::try_parse_from(["clank"]);
        assert!(
            result.is_ok(),
            "expected Ok for no-arg invocation: {result:?}"
        );
    }

    #[test]
    fn rejects_unknown_flag() {
        let result = Cli::try_parse_from(["clank", "--unknown-flag-xyz"]);
        assert!(
            result.is_err(),
            "expected Err for unknown flag, got: {result:?}"
        );
    }

    #[test]
    fn version_matches_cargo_pkg_version() {
        // Verify the version embedded by clap matches the crate version.
        // Guards against Cargo.toml version drifting from what --version prints.
        let cmd = Cli::command();
        assert_eq!(
            cmd.get_version(),
            Some(env!("CARGO_PKG_VERSION")),
            "clap version does not match CARGO_PKG_VERSION"
        );
    }

    #[test]
    fn name_is_clank() {
        let cmd = Cli::command();
        assert_eq!(cmd.get_name(), "clank");
    }

    #[test]
    fn about_mentions_ai_native_shell() {
        let cmd = Cli::command();
        let about = cmd.get_about().map(ToString::to_string).unwrap_or_default();
        assert!(
            about.contains("AI-native shell"),
            "about string should mention 'AI-native shell', got: {about:?}"
        );
    }
}
