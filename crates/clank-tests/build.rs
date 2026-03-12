//! Build script for clank-tests.
//!
//! Resolves the paths to the compiled `clank` binaries (native and WASM) and
//! exports them as environment variables for use in test code:
//!
//! - `CARGO_BIN_EXE_clank` — native binary (same profile as the test build)
//! - `CARGO_WASM_clank` — `wasm32-wasip2` debug binary
//!
//! Cargo only sets `CARGO_BIN_EXE_*` for binaries within the same package.
//! Since `clank-tests` is a separate crate, we replicate that behaviour here.

fn main() {
    // OUT_DIR is inside target/<profile>/build/clank-tests-*/out/
    // Navigate up to target/<profile>/ to find binaries.
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
    let target_profile_dir = std::path::Path::new(&out_dir)
        .ancestors()
        .nth(3)
        .expect("unexpected OUT_DIR depth");

    // Native binary
    let binary_name = if cfg!(target_os = "windows") {
        "clank.exe"
    } else {
        "clank"
    };
    let native_binary = target_profile_dir.join(binary_name);
    println!(
        "cargo:rustc-env=CARGO_BIN_EXE_clank={}",
        native_binary.display()
    );

    // WASM binary — always in target/wasm32-wasip2/debug/ regardless of host profile.
    // Navigate from target/<profile>/ up to target/, then into wasm32-wasip2/debug/.
    let target_dir = target_profile_dir
        .parent()
        .expect("unexpected target dir structure");
    let wasm_binary = target_dir
        .join("wasm32-wasip2")
        .join("debug")
        .join("clank.wasm");
    println!("cargo:rustc-env=CARGO_WASM_clank={}", wasm_binary.display());
}
