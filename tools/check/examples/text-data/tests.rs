use super::*;
use sha2::{Digest, Sha256};

#[test]
fn arguments_preserve_offline_selection_and_reject_missing_values() -> Result {
    let parse_args = |args: &[&str]| parse(args.iter().map(OsString::from));
    assert_eq!(
        parse_args(&["words", "--check", "--from", "local inputs"])?,
        Options {
            group: Group::Words,
            from: Some("local inputs".into()),
            check: true
        }
    );
    assert_eq!(
        parse_args(&["hyphenation"])?,
        Options {
            group: Group::Hyphenation,
            from: None,
            check: false
        }
    );
    for invalid in [
        &[][..],
        &["other"],
        &["words", "--from"],
        &["hyphenation", "--from", "--check"],
        &["words", "--from", "a", "--from", "b"],
        &["words", "--check", "--check"],
        &["words", "unexpected"],
    ] {
        assert!(parse_args(invalid).is_err(), "{invalid:?}");
    }
    Ok(())
}

#[test]
fn check_reports_stale_data_without_writing_files_or_directories() -> Result {
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("packed");
    let pack = || -> Result<Packed> {
        let mut data = Packed::default();
        data.add(
            "thai.bin".into(),
            words::pack("thai", 0x0e00, "# test\nกข\nก")?,
        );
        Ok(data)
    };
    let error = pack()?.finish(&out, true).expect_err("missing").to_string();
    assert!(error.contains("thai.bin") && error.contains("LICENSES.txt"));
    assert!(!out.exists());
    assert_eq!(pack()?.finish(&out, false)?, ["thai: 2 words, 4 bytes"]);
    assert_eq!(fs::read(out.join("thai.bin"))?, [0, 0x81, 1, 0x82]);
    pack()?.finish(&out, true)?;
    fs::write(out.join("thai.bin"), "stale")?;
    let error = pack()?.finish(&out, true).expect_err("stale").to_string();
    assert!(error.contains("thai.bin") && !error.contains("LICENSES.txt"));
    assert_eq!(fs::read(out.join("thai.bin"))?, b"stale");
    Ok(())
}

#[test]
fn local_inputs_preserve_source_bytes_and_never_fall_back_to_downloads() -> Result {
    let dir = tempfile::tempdir()?;
    let inputs = Inputs::new(Some(dir.path().to_owned()));
    let raw = "\u{feff}# local\r\nก\r\n";
    let name = "thaidict.txt";
    let hash = format!("{:x}", Sha256::digest(raw.as_bytes()));
    assert!(inputs.read(name, &hash).is_err());
    fs::write(dir.path().join(name), raw)?;
    assert_eq!(inputs.read(name, &hash)?, raw);
    fs::write(dir.path().join(name), raw.trim())?;
    assert!(
        inputs
            .read(name, &hash)
            .expect_err("digest")
            .to_string()
            .contains("sha256")
    );
    let invalid = [0xff, 0xff];
    fs::write(dir.path().join(name), invalid)?;
    assert!(
        inputs
            .read(name, &format!("{:x}", Sha256::digest(invalid)))
            .is_err()
    );
    Ok(())
}

#[test]
fn a_bad_input_cannot_replace_existing_tables() -> Result {
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("words");
    fs::create_dir(&out)?;
    fs::write(out.join("thai.bin"), "valid")?;
    fs::write(dir.path().join("thaidict.txt"), "tampered")?;
    let options = Options {
        group: Group::Words,
        from: Some(dir.path().into()),
        check: false,
    };
    let error = generate(options, dir.path()).expect_err("modified input");
    assert!(error.to_string().contains("thaidict.txt"));
    assert_eq!(fs::read(out.join("thai.bin"))?, b"valid");
    assert!(!out.join("LICENSES.txt").exists());
    Ok(())
}
