//! Enforce the objective file rule. Host requirements still need review.
use crate::Result;
use std::process::Command;

pub(super) fn check(args: &[String]) -> Result {
    let [base] = args else {
        return Err("usage: dui-check rust-policy <base>".into());
    };
    // Do not let Git's similarity heuristic hide a new path behind a rename.
    let changes = Command::new("git")
        .args([
            "diff",
            "--no-ext-diff",
            "--no-renames",
            "--diff-filter=A",
            "--name-only",
            "-z",
            "--end-of-options",
            base,
            "HEAD",
            "--",
        ])
        .output()?;
    if !changes.status.success() {
        return Err(format!("cannot compare Rust policy inputs with {base:?}").into());
    }
    check_paths(&changes.stdout)
}

fn check_paths(added: &[u8]) -> Result {
    let violations: Vec<_> = added
        .split(|byte| *byte == 0)
        .filter(|path| {
            path.last_chunk::<4>()
                .is_some_and(|s| s.eq_ignore_ascii_case(b".mjs"))
        })
        .map(|path| format!("{:?}", String::from_utf8_lossy(path)))
        .collect();
    if violations.is_empty() {
        return Ok(());
    }
    Err(format!(
        "New .mjs files are forbidden. Use Rust or a documented TypeScript host binding. See docs/en/architecture.md#rust-policy.\n{}",
        violations.join("\n")
    )
    .into())
}

#[cfg(test)]
mod tests {
    use super::check_paths;

    #[test]
    fn new_modules_cannot_hide_in_renames_or_unusual_paths() {
        let names = b"tools/run.rs\0a\nfile.mjs\0a b.MJS\0folder/\xff.mjs\0";
        let error = check_paths(names)
            .expect_err("forbidden modules")
            .to_string();
        assert!(error.contains(r"a\nfile.mjs"));
        assert!(error.contains("a b.MJS"));
        assert!(error.contains("folder/"));
        assert!(!error.contains("tools/run.rs"));
    }

    #[test]
    fn generated_names_inside_directories_do_not_block_rust_or_bindings() {
        check_paths(b"").expect("no additions");
        check_paths(b"rules.mjs/data.rs\0wasm.mjs.md\0host.mts\0model.rs\0")
            .expect("no module files");
    }
}
