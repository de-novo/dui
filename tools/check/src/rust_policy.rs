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
            "--diff-filter=AD",
            "--name-status",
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

fn check_paths(changes: &[u8]) -> Result {
    let mut removes_module = false;
    let mut modules = Vec::new();
    let mut bindings = Vec::new();
    let mut fields = changes.split(|b| *b == 0).filter(|f| !f.is_empty());
    while let Some(status) = fields.next() {
        let path = fields.next().ok_or("missing Git path")?;
        let extension = path.last_chunk::<4>();
        let module = extension.is_some_and(|s| s.eq_ignore_ascii_case(b".mjs"));
        match status {
            b"D" => removes_module |= module,
            b"A" if module => modules.push(path),
            b"A" if extension.is_some_and(|s| s.eq_ignore_ascii_case(b".mts"))
                && !path
                    .last_chunk::<6>()
                    .is_some_and(|s| s.eq_ignore_ascii_case(b".d.mts")) =>
            {
                bindings.push(path);
            }
            b"A" => {}
            _ => return Err("unexpected Git change status".into()),
        }
    }
    if removes_module {
        modules.extend(bindings);
    }
    if modules.is_empty() {
        return Ok(());
    }
    let names = modules
        .iter()
        .map(|p| format!("{:?}", String::from_utf8_lossy(p)))
        .collect::<Vec<_>>();
    Err(format!(
        "New .mjs files are forbidden. When removing .mjs files, migrate directly to Rust without adding executable .mts files. See docs/en/architecture.md#rust-policy.\n{}",
        names.join("\n")
    ).into())
}

#[cfg(test)]
mod tests {
    use super::check_paths;

    #[test]
    fn new_modules_cannot_hide_in_renames_or_unusual_paths() {
        let names = b"A\0tools/run.rs\0A\0a\nfile.mjs\0A\0a b.MJS\0A\0folder/\xff.mjs\0";
        let error = check_paths(names)
            .expect_err("forbidden modules")
            .to_string();
        assert!(error.contains(r"a\nfile.mjs"));
        assert!(error.contains("a b.MJS"));
        assert!(error.contains("folder/"));
        assert!(!error.contains("tools/run.rs"));
    }

    #[test]
    fn migrations_reject_executable_typescript_in_either_order() {
        for diff in [
            &b"D\0a.mjs\0A\0a.mts\0"[..],
            b"A\0other/host.MTS\0A\0new.rs\0D\0old.MJS\0",
        ] {
            assert!(check_paths(diff).is_err());
        }
    }

    #[test]
    fn rust_and_declarations_are_valid_migration_outputs() {
        check_paths(b"D\0foo.mjs\0A\0foo.d.mts\0A\0foo.rs\0").expect("Rust with types");
        check_paths(b"").expect("no changes");
        check_paths(b"D\0old.rs\0A\0rules.mjs/data.rs\0A\0host.mts\0")
            .expect("independent binding");
        assert!(check_paths(b"A\0").is_err());
    }
}
