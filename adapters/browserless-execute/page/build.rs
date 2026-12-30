//! The engine counts the memory of this module when it decides to collect garbage. A stack of one
//! megabyte, the default, would be nearly all of it.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-link-arg-cdylib=-zstack-size=131072");
}
