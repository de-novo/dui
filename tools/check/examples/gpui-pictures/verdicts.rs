use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

use crate::Row;

const OPTIONS: [&str; 2] = ["--line-height", "24"];

#[derive(Default, serde::Deserialize)]
struct Verdicts {
    chrome: String,
    pictures: BTreeMap<String, String>,
}

fn picture_verdict(row: &Row) -> String {
    if let Some(reasons) = &row.undrawn {
        format!("not drawn by Chrome: {}", reasons.join("; "))
    } else if row.equal {
        "equal".into()
    } else if row.pixels < 0 {
        format!(
            "no picture: {}",
            row.text.split('\n').next().unwrap_or_default()
        )
    } else if row.reported.is_empty() {
        "differs".into()
    } else {
        format!("differs; dui reports: {}", row.reported.join("; "))
    }
}

pub fn record(
    file: &Path,
    chrome: &str,
    line_height: Option<&str>,
    rows: &[Row],
    origins: &[(String, String)],
) -> Result<usize, Box<dyn Error + Send + Sync>> {
    if line_height != Some(OPTIONS[1]) {
        return Err(format!("verdicts are recorded with {}", OPTIONS.join(" ")).into());
    }
    let chrome = chrome.trim();
    let Verdicts {
        chrome: previous,
        mut pictures,
    } = match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Verdicts::default(),
        Err(error) => return Err(error.into()),
    };
    if !pictures.is_empty() && previous != chrome {
        return Err(format!("the verdicts were recorded with {previous}, not {chrome}").into());
    }

    let origins: BTreeMap<_, _> = origins
        .iter()
        .map(|(name, origin)| (name.as_str(), origin.as_str()))
        .collect();
    let mut saved = 0;
    for row in rows {
        if origins.get(row.name.as_str()).copied() == Some("pictures") {
            continue;
        }
        let name = row.name.strip_suffix(".json").unwrap_or(&row.name);
        pictures.insert(name.to_owned(), picture_verdict(row));
        saved += 1;
    }

    // JavaScript's default string sort compares UTF-16 code units.
    let mut entries: Vec<_> = pictures.into_iter().collect();
    entries.sort_unstable_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
    let directory = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut output = tempfile::NamedTempFile::new_in(directory)?;
    if let Ok(metadata) = fs::metadata(file) {
        output.as_file().set_permissions(metadata.permissions())?;
    }
    writeln!(output, "{{")?;
    writeln!(output, "\"chrome\": {},", serde_json::to_string(chrome)?)?;
    writeln!(output, "\"options\": {},", serde_json::to_string(&OPTIONS)?)?;
    writeln!(output, "\"pictures\": {{")?;
    for (index, (name, verdict)) in entries.iter().enumerate() {
        if index != 0 {
            writeln!(output, ",")?;
        }
        write!(
            output,
            "  {}: {}",
            serde_json::to_string(name)?,
            serde_json::to_string(verdict)?
        )?;
    }
    writeln!(output, "\n}}\n}}")?;
    output.persist(file)?;
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str) -> Row {
        Row {
            name: name.into(),
            pixels: 0,
            text: String::new(),
            reported: vec![],
            undrawn: None,
            equal: true,
        }
    }

    #[test]
    fn verdict_precedence_and_diagnostics() {
        let mut sample = row("test");
        sample.undrawn = Some(vec![]);
        assert_eq!(picture_verdict(&sample), "not drawn by Chrome: ");
        sample.undrawn = Some(vec!["a".into(), "b".into()]);
        assert_eq!(picture_verdict(&sample), "not drawn by Chrome: a; b");
        sample.undrawn = None;
        sample.equal = false;
        assert_eq!(picture_verdict(&sample), "differs");
        sample.reported = vec!["a".into(), "b".into()];
        assert_eq!(picture_verdict(&sample), "differs; dui reports: a; b");
        sample.pixels = -1;
        sample.text = "failed\r\ntrace".into();
        assert_eq!(picture_verdict(&sample), "no picture: failed\r");
    }

    #[test]
    fn merges_cells_in_utf16_order() -> Result<(), Box<dyn Error + Send + Sync>> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("results.json");
        record(
            &file,
            "C",
            Some("24"),
            &[row("\u{e000}.json"), row("x.json")],
            &[],
        )?;
        let mut changed = row("x.json");
        changed.equal = false;
        let origins = [("skip.json".into(), "pictures".into())];
        assert_eq!(
            record(
                &file,
                "C\n",
                Some("24"),
                &[changed, row("skip.json"), row("😀\".json")],
                &origins
            )?,
            2
        );
        assert_eq!(
            fs::read_to_string(file)?,
            concat!(
                "{\n\"chrome\": \"C\",\n\"options\": [\"--line-height\",\"24\"],\n\"pictures\": {\n",
                "  \"x\": \"differs\",\n  \"😀\\\"\": \"equal\",\n  \"\u{e000}\": \"equal\"\n}\n}\n"
            )
        );
        Ok(())
    }

    #[test]
    fn failures_keep_evidence() -> Result<(), Box<dyn Error + Send + Sync>> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("results.json");
        record(&file, "A", Some("24"), &[row("old.json")], &[])?;
        let original = fs::read(&file)?;
        for height in [None, Some("24.0"), Some("024")] {
            assert_eq!(
                record(&file, "B", height, &[], &[])
                    .expect_err("invalid height")
                    .to_string(),
                "verdicts are recorded with --line-height 24"
            );
        }
        assert_eq!(
            record(&file, "B", Some("24"), &[], &[])
                .expect_err("wrong version")
                .to_string(),
            "the verdicts were recorded with A, not B"
        );
        assert_eq!(fs::read(&file)?, original);
        fs::write(&file, "{")?;
        assert!(record(&file, "A", Some("24"), &[], &[]).is_err());
        assert_eq!(fs::read(file)?, b"{");
        Ok(())
    }
}
