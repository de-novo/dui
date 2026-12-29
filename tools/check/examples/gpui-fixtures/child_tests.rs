use std::{fs, path::Path, process::Command, time::Duration};

#[test]
fn fixture_process_contract() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let binary = temp
        .path()
        .join(format!("fixture-tool{}", std::env::consts::EXE_SUFFIX));
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples/gpui-fixtures/child_tests/fixture_tool.rs");
    assert!(
        Command::new("rustc")
            .arg("--edition=2024")
            .arg(source)
            .arg("-o")
            .arg(&binary)
            .status()?
            .success()
    );

    let fixtures = temp.path().join("fixtures");
    fs::create_dir(&fixtures)?;
    let wrap = fixtures.join("layout-wrap-390.json");
    let max = fixtures.join("layout-max-width.json");
    let fallback = fixtures.join("fallback-inheritance.json");
    for input in [&wrap, &max, &fallback] {
        fs::write(input, "ok")?;
    }
    let verify = |timeout| crate::layout::verify(&fixtures, &binary, timeout);
    let timeout = Duration::from_secs(3);
    verify(timeout)?;
    for input in [&wrap, &max, &fallback] {
        assert!(input.with_extension("seen").exists(), "{}", input.display());
    }

    let target = temp.path().join("target");
    fs::create_dir_all(&target)?;
    fs::copy(
        wrap.with_extension("seen"),
        target.join("layout-wrap-390.json.bounds.json"),
    )?;
    for mode in ["missing", "exit", "wrong", "hang"] {
        fs::write(&wrap, mode)?;
        let limit = if mode == "hang" {
            Duration::from_millis(500)
        } else {
            timeout
        };
        assert!(verify(limit).is_err(), "accepted {mode}");
    }

    fs::write(&wrap, "ok")?;
    assert_eq!(crate::models::validate(&fixtures, &binary)?, 3);
    fs::write(&max, "first failure")?;
    fs::write(&fallback, "second failure")?;
    let errors = crate::models::validate(&fixtures, &binary).expect_err("invalid models");
    for message in ["first failure", "second failure"] {
        assert!(errors.contains(message), "{errors}");
    }
    Ok(())
}
