fn main() {
    println!("cargo:rerun-if-env-changed=TRIAL_STACK");
    let size = std::env::var("TRIAL_STACK").unwrap_or("131072".into());
    println!("cargo:rustc-link-arg-cdylib=-zstack-size={size}");
}
