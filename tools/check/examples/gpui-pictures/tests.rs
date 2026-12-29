use super::*;

#[test]
fn a_job_list_alone_does_not_authorize_cleanup() -> Result<()> {
    let root = tempfile::tempdir()?;
    fs::create_dir(root.path().join("models"))?;
    let notes = root.path().join("models/notes.json");
    fs::write(&notes, "private")?;
    fs::write(root.path().join("dui.tsv"), "")?;
    assert!(output::stage(root.path()).is_err());
    assert_eq!(fs::read_to_string(notes)?, "private");
    assert!(root.path().join("dui.tsv").exists());
    Ok(())
}

#[test]
fn retries_preserve_only_the_last_complete_run() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let out = dir.path();
    let generate = |name: &str| -> Result<tempfile::TempDir> {
        let work = output::stage(out)?;
        fs::create_dir(work.path().join("models"))?;
        fs::write(work.path().join("models").join(name), "{}")?;
        jobs::job_list(work.path(), "dui", &[name.to_owned()], "390", "844")?;
        Ok(work)
    };
    // A failed first draw drops only the private workspace.
    drop(generate("aborted.json")?);
    assert_eq!(fs::read_dir(out)?.count(), 0);
    output::publish(out, &generate("one.json")?)?;
    let old = out.join("models/one.json");
    let unrelated = out.join("notes");
    fs::write(&unrelated, "preserve")?;
    drop(generate("aborted.json")?);
    assert!(old.is_file());
    let next = generate("two.json")?;
    let foreign = out.join("models/new.json");
    fs::write(&foreign, "new")?;
    assert!(output::publish(out, &next).is_err());
    assert_eq!(fs::read_to_string(&foreign)?, "new");
    fs::remove_file(foreign)?;
    output::publish(out, &next)?;
    assert!(!old.exists());
    assert_eq!(fs::read_to_string(unrelated)?, "preserve");
    let second = out.join("models/two.json");
    assert!(fs::read_to_string(out.join("dui.tsv"))?.starts_with(&*second.to_string_lossy()));
    fs::write(&second, "edited")?;
    assert!(output::stage(out).is_err());
    assert_eq!(fs::read_to_string(second)?, "edited");
    Ok(())
}

#[cfg(unix)]
#[test]
fn output_never_follows_links() -> Result<()> {
    let root = tempfile::tempdir()?;
    let out = root.path().join("out");
    fs::create_dir(&out)?;
    let target = root.path().join("elsewhere");
    fs::create_dir(&target)?;
    let link = out.join("dui");
    std::os::unix::fs::symlink(&target, &link)?;
    assert!(output::stage(&out).is_err());
    fs::remove_file(link)?;
    std::os::unix::fs::symlink(target.join("missing"), out.join("chrome.tsv"))?;
    assert!(output::stage(&out).is_err());
    Ok(())
}

#[test]
fn cli_verdict_paths_match_the_calling_directory() {
    assert_eq!(
        relative(
            Path::new("/base/repo"),
            Path::new("/base/out/verdicts.json")
        ),
        Path::new("../out/verdicts.json")
    );
}

#[test]
fn explicit_reports_cannot_change_managed_outputs() -> Result<()> {
    let root = tempfile::tempdir()?;
    let out = root.path();
    fs::create_dir(out.join("models"))?;
    for name in [
        "models/notes.json",
        "dui.tsv",
        "chrome.tsv",
        "dui.tsv.2",
        ".dui-gpui-pictures.json",
        "models/../dui.tsv",
    ] {
        assert!(output::report_path(out, &out.join(name)).is_err(), "{name}");
    }
    assert!(output::report_path(out, &out.join("rows.json")).is_ok());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(out.join("models"), out.join("alias"))?;
        assert!(output::report_path(out, &out.join("alias/results.json")).is_err());
    }
    Ok(())
}

#[test]
fn report_aliases_are_rejected_before_drawing() -> Result<()> {
    let root = tempfile::tempdir()?;
    let out = root.path().join("out");
    let ledger = root.path().join("RESULTS.json");
    let json = root.path().join("results.json");
    let before = output::same_report(&json, &ledger)?;
    assert!(!json.try_exists()? && !ledger.try_exists()?);
    fs::write(&ledger, "existing verdicts")?;
    assert_eq!(before, json.try_exists()?);
    assert_eq!(output::same_report(&json, &ledger)?, before);
    assert!(!output::same_report(
        &ledger,
        &root.path().join("other.json")
    )?);
    let reject = |rows: &Path| -> Result<()> {
        let mut options = args::parse(root.path(), [])?;
        options.out = out.clone();
        options.line_height = Some("24".into());
        options.json = Some(rows.into());
        options.verdicts = Some(ledger.clone());
        let error = run(root.path(), options).expect_err("same report path");
        assert_eq!(
            error.to_string(),
            "expected separate --json and --verdicts files"
        );
        assert_eq!(fs::read_to_string(&ledger)?, "existing verdicts");
        assert_eq!(fs::read_dir(&out)?.count(), 0);
        Ok(())
    };
    reject(&ledger)?;
    if before {
        reject(&json)?;
    }
    #[cfg(unix)]
    {
        let other = root.path().join("linked.json");
        fs::hard_link(&ledger, &other)?;
        reject(&other)?;
    }
    Ok(())
}
