//! Real child processes and input files. A replay never changes what it reads.
use super::*;
use crate::{
    files::{digest, input_evidence, is_digest},
    replay::{Environment, Request, arguments, replay},
};
use std::os::unix::fs::symlink;

fn request<'a>(job: &'a crate::replay::Job, model: &'a Path) -> Request<'a> {
    Request {
        binary: Path::new("dui"),
        model,
        job,
        root: None,
        environment: Environment::default(),
    }
}

fn follows(args: &[String], option: &str) -> Option<String> {
    let at = args.iter().position(|arg| arg == option)?;
    args.get(at + 1).cloned()
}

#[test]
fn arguments_name_only_what_the_case_selects() -> Result {
    let mut job = item()?.job;
    let model = Path::new("source-model.json");
    let plain = arguments(&request(&job, model));
    assert_eq!(follows(&plain, "--execute-root"), None);
    assert_eq!(follows(&plain, "--execute-time-ms"), None);
    let mounted = arguments(&Request {
        root: Some(Path::new("/build")),
        environment: Environment {
            site_prefix: Some("/app/v1/"),
            ..Environment::default()
        },
        ..request(&job, model)
    });
    assert_eq!(
        follows(&mounted, "--execute-root").as_deref(),
        Some("/build")
    );
    assert_eq!(
        follows(&mounted, "--execute-site-prefix").as_deref(),
        Some("/app/v1/")
    );
    assert_eq!(follows(&mounted, "--execute-asset-prefix"), None);
    let served = arguments(&Request {
        environment: Environment {
            origin: Some("https://dui.local"),
            inputs: Some(Path::new("/inputs.json")),
            asset_prefix: Some("/site/v1/"),
            ..Environment::default()
        },
        ..request(&job, model)
    });
    assert_eq!(
        follows(&served, "--execute-base-url").as_deref(),
        Some(START)
    );
    assert_eq!(
        follows(&served, "--inputs").as_deref(),
        Some("/inputs.json")
    );
    assert_eq!(
        follows(&served, "--execute-asset-prefix").as_deref(),
        Some("/site/v1/")
    );
    job.time_ms = Some(500);
    let timed = arguments(&request(&job, model));
    assert_eq!(timed[timed.len() - 2..], ["--execute-time-ms", "500"]);
    assert!(!timed.iter().any(|arg| arg == "--capture"));
    Ok(())
}

#[test]
fn a_real_replay_isolates_writes_and_omits_inherited_secrets() -> Result {
    let folder = Folder::new()?;
    folder.write("browserless-next/shell.html", "fixture")?;
    let model = folder.write("source-model.json", "{}")?;
    folder.write("snapshot.json", "{}")?;
    folder.write("asset-a.ttf", "font")?;
    // Cargo sets this for every test, so it stands for any variable of the caller.
    assert!(std::env::var_os("CARGO_MANIFEST_DIR").is_some());
    let binary = folder.script(
        "probe",
        r#"if printenv CARGO_MANIFEST_DIR >/dev/null; then exit 1; fi
test "$DUI_OFFLINE" = 1
test "$2" = "$HOME/source-model.json"
test -f "$HOME/snapshot.json"
test -f "$HOME/browserless-next/shell.html"
test -f "$HOME/asset-a.ttf"
echo changed > "$HOME/asset-a.ttf"
echo derived > "$HOME/asset-derived.ttf"
echo '{"execution":{"status":"executed"}}'
"#,
    )?;
    let before = digest(folder.0.path())?;
    let job = item()?.job;
    let result = replay(&Request {
        binary: &binary,
        ..request(&job, &model)
    })?;
    assert!(result["status"].is("executed"), "{}", result.text());
    assert_eq!(digest(folder.0.path())?, before);
    Ok(())
}

#[test]
fn input_bundles_have_portable_identities_and_reject_escaping_links() -> Result {
    let folder = Folder::new()?;
    let bundle = |name: &str| {
        folder.write(&format!("{name}/blob"), "same")?;
        folder.write(
            &format!("{name}/inputs.json"),
            r#"{"assets":{"a":{"file":"blob"}}}"#,
        )
    };
    let (a, b) = (bundle("one")?, bundle("two")?);
    let evidence = input_evidence(Some(&a))?;
    assert!(is_digest(&evidence.0) && is_digest(&evidence.1));
    assert!(evidence == input_evidence(Some(&b))?);
    let blob = folder.path("two/blob");
    fs::remove_file(&blob)?;
    symlink(folder.path("one/blob"), &blob)?;
    fails(input_evidence(Some(&b)), "inside its archive");
    Ok(())
}

#[test]
fn an_input_bundle_can_be_named_without_its_folder() -> Result {
    const TEST: &str = "tests::archive::an_input_bundle_can_be_named_without_its_folder";
    if is_child() {
        let bare = input_evidence(Some(Path::new("inputs.json")))?;
        assert!(is_digest(&bare.0) && is_digest(&bare.1));
        return Ok(());
    }
    let folder = Folder::new()?;
    folder.write("photo.bin", "image")?;
    folder.write("inputs.json", r#"{"assets":{"a":{"file":"photo.bin"}}}"#)?;
    child(TEST, |command| {
        command.current_dir(folder.0.path());
    })
}

#[test]
fn a_replay_that_prints_too_much_failed_rather_than_ran_out_of_time() -> Result {
    let folder = Folder::new()?;
    let model = folder.write("source-model.json", "{}")?;
    let loud = folder.script("loud", "head -c 67108865 /dev/zero\n")?;
    let job = item()?.job;
    let request = Request {
        binary: &loud,
        ..request(&job, &model)
    };
    assert!(replay(&request)?["status"].is("failed"));
    Ok(())
}
