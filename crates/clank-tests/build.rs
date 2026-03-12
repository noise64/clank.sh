//! Build script for clank-tests.
//!
//! Resolves the path to the compiled `clank` binary and exports it as the
//! `CARGO_BIN_EXE_clank` environment variable so that `env!("CARGO_BIN_EXE_clank")`
//! works in test code.
//!
//! Cargo only sets `CARGO_BIN_EXE_*` for binaries within the same package.
//! Since `clank-tests` is a separate crate, we replicate that behaviour here.

fn main() {
    // OUT_DIR is inside target/<profile>/build/clank-tests-*/out/
    // Navigate up to target/<profile>/ to find the binary.
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
    let target_profile_dir = std::path::Path::new(&out_dir)
        .ancestors()
        .nth(3)
        .expect("unexpected OUT_DIR depth");

    let binary_name = if cfg!(target_os = "windows") {
        "clank.exe"
    } else {
        "clank"
    };

    let binary = target_profile_dir.join(binary_name);
    println!("cargo:rustc-env=CARGO_BIN_EXE_clank={}", binary.display());
}
