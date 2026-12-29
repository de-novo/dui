//! Let the offline Node host put the Wasm stack back after an exception.
use std::env::var;
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if var("CARGO_CFG_TARGET_ARCH").is_ok_and(|arch| arch == "wasm32") {
        // The kind for examples does not reach an example that is a cdylib.
        println!("cargo:rustc-link-arg=--export=__stack_pointer");
    }
}
