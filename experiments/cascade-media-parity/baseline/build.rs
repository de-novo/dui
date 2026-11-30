use std::path::{Path, PathBuf};
use std::process::Command;

const COMMIT: &str = "0276127126ded559680f2caae34fea582deddc8e";
const BLOB: &str = "03250028a6bf760d31e8fe353f71ea245afb9fdf";
const FUNCTION_SHA256: &str = "d60caef511986dbc1d24a7e77377fd2f64a4665882c0b38e121f97835728faa1";
const MARKER: &str = "fn width_query(raw: &str, width: u32) -> Option<bool> {";

fn git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("git {}: {error}", args.join(" ")));
    if !output.status.success() {
        panic!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    String::from_utf8(output.stdout).expect("git output is utf-8")
}

fn extract_function(source: &str) -> &str {
    let start = source
        .find(MARKER)
        .unwrap_or_else(|| panic!("pinned built.rs has no width_query"));
    let open = source[start..]
        .find('{')
        .map(|offset| start + offset)
        .expect("width_query opening brace");
    let mut depth = 0usize;
    for (index, byte) in source.as_bytes().iter().enumerate().skip(open) {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return &source[start..=index];
                }
            }
            _ => {}
        }
    }
    panic!("width_query has no closing brace");
}

fn sha256(text: &str) -> String {
    let output = Command::new("python3")
        .arg("-c")
        .arg("import hashlib,sys; print(hashlib.sha256(sys.stdin.buffer.read()).hexdigest())")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("python3");
    use std::io::Write;
    let mut child = output;
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(text.as_bytes())
        .expect("write function");
    let finished = child.wait_with_output().expect("python3 sha256");
    if !finished.status.success() {
        panic!("python3 sha256 failed");
    }
    String::from_utf8(finished.stdout)
        .expect("hex")
        .trim()
        .to_owned()
}

fn main() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo = manifest.join("../..");
    let spec = format!("{COMMIT}:crates/dui-lang-typescript/src/style/built.rs");
    let blob = git(&repo, &["rev-parse", &spec]);
    let blob = blob.trim();
    if blob != BLOB {
        panic!("pinned blob is {blob}, expected {BLOB}");
    }
    let source = git(&repo, &["show", &spec]);
    let function = extract_function(&source);
    let digest = sha256(function);
    if digest != FUNCTION_SHA256 {
        panic!("width_query sha256 is {digest}, expected {FUNCTION_SHA256}");
    }
    let generated = format!(
        "pub const PINNED_COMMIT: &str = {COMMIT:?};\n\
         pub const PINNED_BLOB: &str = {BLOB:?};\n\
         pub const FUNCTION_SHA256: &str = {FUNCTION_SHA256:?};\n\
         {function}\n\
         pub fn call_width_query(raw: &str, width: u32) -> Option<bool> {{\n    \
             width_query(raw, width)\n\
         }}\n"
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("width_query.rs");
    std::fs::write(&out, generated).expect("write width_query.rs");
    println!("cargo:rerun-if-changed=build.rs");
}
