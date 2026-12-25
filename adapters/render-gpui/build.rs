//! Gives the browser viewer as much stack as a program has on a desktop.

/// The main thread has this much on macOS and on Linux. A linker for WebAssembly gives 1 MiB, which
/// a page with 40 nested elements needs.
const STACK_BYTES: u32 = 8 * 1024 * 1024;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo::rustc-link-arg-bins=-zstack-size={STACK_BYTES}");
    }
}
