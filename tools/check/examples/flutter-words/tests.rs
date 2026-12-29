use super::*;
use serde_json::json;

const SYMBOLS: &str = r#"
  'en': intl.DateSymbols(
    MONTHS: const <String>['January', 'May'],
    STANDALONEMONTHS: const <String>['January', 'May'],
    NARROWWEEKDAYS: const <String>['S', 'M'],
  ),
  'ko': intl.DateSymbols(
    ZERODIGIT: '\u0030',
    MONTHS: const <String>['1월', '5월'],
    STANDALONEMONTHS: const <String>['일월', '오월'],
    NARROWWEEKDAYS: const <String>['\u{c77c}', '월'],
  ),
  'ko': <String, String>{
    'd': 'dd일',
    'y': "y '년'",
  },
"#;

const USUAL: &str = r"class DefaultMaterialLocalizations implements MaterialLocalizations {
  String get okButtonLabel => 'OK';
  String get cancelButtonLabel =>
      'Cancel';
  String get dialogLabel => 'Dialog';
}
";

fn fixture(root: &Path) -> Result<()> {
    let folder = root.join(SOURCE);
    fs::create_dir_all(&folder)?;
    fs::create_dir_all(root.join("bin/cache"))?;
    fs::write(
        root.join("bin/cache/flutter.version.json"),
        r#"{"frameworkRevision":"abc","flutterVersion":"1.2.3"}"#,
    )?;
    fs::write(folder.join(DATES), SYMBOLS)?;
    for (library, path) in DEFAULTS {
        let file = root.join("packages/flutter/lib/src").join(path);
        fs::create_dir_all(file.parent().expect("localizations directory"))?;
        fs::write(file, USUAL)?;
        fs::write(
            folder.join(format!("{library}_en.arb")),
            r#"{"okButtonLabel":"OK","cancelButtonLabel":"Cancel","@okButtonLabel":{},"dialogLabel":"Dialog","expandedHint":"Expanded","timerOther":"hours"}"#,
        )?;
    }
    fs::write(
        folder.join("material_ko.arb"),
        r#"{"okButtonLabel":"OK","cancelButtonLabel":"취소","timerOther":"hours"}"#,
    )?;
    fs::write(
        folder.join("material_ko_KR.arb"),
        r#"{"okButtonLabel":"OK","cancelButtonLabel":"취소","special":"KR"}"#,
    )?;
    fs::write(folder.join("other_ko.arb"), "ignored but hashed")?;
    Ok(())
}

#[test]
fn sdk_check_write_and_inheritance() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fixture(root)?;
    let table = root.join("table.json");
    fs::write(&table, "stale")?;
    assert_eq!(
        run(root, &table, false).expect_err("stale").to_string(),
        format!("{TABLE} is not what the SDK says: run with --write")
    );
    assert_eq!(read(&table)?, "stale");
    run(root, &table, true)?;
    run(root, &table, false)?;
    let output = read(&table)?;
    // Byte-for-byte output of the original generator at 6b6db2feb.
    assert_eq!(
        format!("{:x}", Sha256::digest(&output)),
        "e43db297a3586447e1f18b11e0e90d0a9831a0e3e01fc7799b96a97fdc3ef4b0"
    );
    let value: Value = serde_json::from_str(&output)?;
    assert_eq!(value["source"]["files"], 7);
    assert_eq!(value["source"]["version"], "1.2.3");
    let languages = &value["languages"];
    assert_eq!(
        languages["en"]["material"],
        json!({"okButtonLabel":"OK","cancelButtonLabel":"Cancel","timerOther":"hours"})
    );
    assert!(languages["en"]["dates"].get("monthsAlone").is_none());
    assert_eq!(
        languages["ko"]["material"],
        json!({"cancelButtonLabel":"취소","timerOther":"hours"})
    );
    assert_eq!(languages["ko_KR"], json!({"material":{"special":"KR"}}));
    assert_eq!(
        languages["ko"]["dates"],
        json!({"weekdays":["일","월"],"months":["1월","5월"],"monthsAlone":["일월","오월"],"zero":"0","day":"{2}일","year":"{} 년"})
    );
    fs::write(
        root.join("packages/flutter/lib/src").join(DEFAULTS[0].1),
        USUAL.replace("Cancel", "CANCEL"),
    )?;
    assert_eq!(
        run(root, &table, true)
            .expect_err("different defaults")
            .to_string(),
        "The usual localizations have other words than the table: material.cancelButtonLabel"
    );
    assert_eq!(read(&table)?, output);
    Ok(())
}

#[test]
fn missing_default_getters_fail() {
    assert_eq!(
        differing_defaults("material", "", &Words::new())
            .expect_err("missing getters")
            .to_string(),
        "No words of the usual localizations of material"
    );
}

#[test]
fn checked_table_has_sdk_provenance_and_weekdays() -> Result<()> {
    let table: Value = serde_json::from_str(&read(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(TABLE),
    )?)?;
    let source = &table["source"];
    assert_eq!(source["license"], "BSD-3-Clause");
    assert!(
        Regex::new(r"github\.com/flutter/flutter/tree/[0-9a-f]{40}/")?
            .is_match(source["url"].as_str().expect("source URL"))
    );
    let languages = table["languages"].as_object().expect("languages");
    let mut without: Vec<_> = languages
        .iter()
        .filter(|(name, lang)| {
            !name.contains('_') && lang["dates"]["weekdays"].as_array().map(Vec::len) != Some(7)
        })
        .map(|(name, _)| name.as_str())
        .collect();
    without.sort();
    assert_eq!(without, ["bo", "ug"]);
    assert_eq!(languages["ko"]["material"]["cancelButtonLabel"], "취소");
    Ok(())
}

#[test]
fn invalid_sdk_cannot_replace_the_table() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fixture(root)?;
    let table = root.join("table.json");
    fs::write(&table, "original")?;
    let folder = root.join(SOURCE);
    fs::remove_file(folder.join(DATES))?;
    assert!(
        run(root, &table, true)
            .expect_err("missing dates")
            .to_string()
            .contains(DATES)
    );
    fs::write(folder.join(DATES), SYMBOLS)?;
    fs::write(folder.join("material_ko.arb"), "{")?;
    assert!(
        run(root, &table, true)
            .expect_err("invalid JSON")
            .to_string()
            .contains("material_ko.arb")
    );
    assert_eq!(read(&table)?, "original");
    Ok(())
}
