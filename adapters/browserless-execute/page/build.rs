//! The engine counts the memory of this module when it decides to collect garbage. A stack of one
//! megabyte, the default, would be nearly all of it. The document needs that much: it calls itself
//! for nested elements.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let document = std::env::var_os("CARGO_FEATURE_DOM").is_some();
    let size = if document { 1 << 20 } else { 1 << 17 };
    println!("cargo:rustc-link-arg-cdylib=-zstack-size={size}");
}
