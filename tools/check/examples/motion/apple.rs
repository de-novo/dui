use super::*;
use std::thread;

fn sources(root: &Path, host: &str) -> Result<Vec<PathBuf>> {
    let mut paths = vec![];
    for name in [host, "motion-host-shared"] {
        let start = paths.len();
        for entry in fs::read_dir(root.join("scripts/platforms").join(name))? {
            let path = entry?.path();
            if path.extension().is_some_and(|s| s == "swift") {
                paths.push(path);
            }
        }
        paths[start..].sort();
    }
    Ok(paths)
}

fn clock(root: &Path, target: &str, folder: &Path) -> Result<PathBuf> {
    let lib = folder.join(format!("libclock-{target}.dylib"));
    run(Command::new("xcrun")
        .args([
            "--sdk",
            "macosx",
            "clang",
            "-dynamiclib",
            "-target",
            target,
            "-framework",
            "QuartzCore",
        ])
        .arg(root.join("scripts/platforms/motion-host-shared/clock.c"))
        .arg("-o")
        .arg(&lib)
        .stdout(Stdio::null()))?;
    Ok(lib)
}

#[derive(Deserialize)]
struct Options {
    folder: PathBuf,
    #[serde(default)]
    alone: bool,
    #[serde(default)]
    held: serde_json::Value,
}

fn shown(host: &Path, kind: &str, cases: Vec<Raw>, options: Options) -> Result<Vec<Raw>> {
    // Real-time cases use one process. Even an empty "alone" group
    // reaches the host, whereas an empty parallel group has no shards.
    let count = if options.alone { 1 } else { 6.min(cases.len()) };
    let mut parts: Vec<Vec<Raw>> = (0..count).map(|_| Vec::new()).collect();
    let total = cases.len();
    for (i, case) in cases.into_iter().enumerate() {
        parts[i % count].push(case);
    }
    let mut results: Vec<Option<Raw>> = (0..total).map(|_| None).collect();
    thread::scope(|scope| -> Result<()> {
        let mut workers = Vec::new();
        for (index, part) in parts.into_iter().enumerate() {
            let file = options.folder.join(format!("{kind}-{index}.json"));
            let held = options.held.as_str().filter(|s| !s.is_empty());
            workers.push(scope.spawn(move || -> Result<Vec<Raw>> {
                fs::write(
                    &file,
                    serde_json::to_vec(&std::collections::BTreeMap::from([(kind, &part)]))?,
                )?;
                let mut cmd = Command::new(host);
                if let Some(lib) = held {
                    cmd.env("DYLD_INSERT_LIBRARIES", lib);
                }
                run(cmd.arg(&file).arg(&file).stdout(Stdio::null()))?;
                let mut found: std::collections::BTreeMap<String, Raw> =
                    serde_json::from_slice(&fs::read(&file)?)?;
                let rows = found
                    .remove(kind)
                    .ok_or_else(|| format!("missing {kind} in {}", file.display()))?;
                let rows: Vec<Raw> = serde_json::from_str(rows.get())?;
                if rows.len() != part.len() {
                    return Err(format!(
                        "{kind}-{index}: expected {} rows, got {}",
                        part.len(),
                        rows.len()
                    )
                    .into());
                }
                Ok(rows)
            }));
        }
        for (index, worker) in workers.into_iter().enumerate() {
            for (slot, row) in results
                .iter_mut()
                .skip(index)
                .step_by(count)
                .zip(worker.join().map_err(|_| "motion host thread failed")??)
            {
                *slot = Some(row);
            }
        }
        Ok(())
    })?;
    results
        .into_iter()
        .map(|row| row.ok_or_else(|| "missing motion row".into()))
        .collect()
}

pub(super) fn rows(source: Raw, groups: Fields, more: Fields) -> Result<String> {
    let mut facts = Fields(vec![("source".into(), source)]);
    for (k, v) in more.0 {
        facts.set(k, v);
    }
    let mut lines = vec![];
    for (key, value) in facts.0 {
        lines.push(format!("{}: {}", serde_json::to_string(&key)?, value.get()));
    }
    for (key, values) in groups.0 {
        let list: Vec<&RawValue> = serde_json::from_str(values.get())?;
        let data = list.iter().map(|v| v.get()).collect::<Vec<_>>().join(",\n");
        lines.push(format!("{}: [\n{data}\n]", serde_json::to_string(&key)?));
    }
    Ok(format!("{{{}}}\n", lines.join(",\n")))
}

pub(super) fn request(root: &Path, op: &str, input: impl io::Read) -> Result<()> {
    let stdout = io::stdout().lock();
    match op {
        "sources" => {
            let (host,): (String,) = serde_json::from_reader(input)?;
            serde_json::to_writer(stdout, &sources(root, &host)?)?;
        }
        "clock" => {
            let (target, folder): (String, PathBuf) = serde_json::from_reader(input)?;
            serde_json::to_writer(stdout, &clock(root, &target, &folder)?)?;
        }
        "show" => {
            let (host, kind, cases, options): (PathBuf, String, Vec<Raw>, Options) =
                serde_json::from_reader(input)?;
            serde_json::to_writer(stdout, &shown(&host, &kind, cases, options)?)?;
        }
        "write" => {
            let (file, source, groups, more): (PathBuf, Raw, Fields, Fields) =
                serde_json::from_reader(input)?;
            fs::write(file, rows(source, groups, more)?)?;
            serde_json::to_writer(stdout, &())?;
        }
        _ => return Err("unknown Apple motion operation".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swift_files_are_sorted_inside_each_host_before_shared_sources() {
        let root = tempfile::tempdir().expect("dir");
        let base = root.path().join("scripts/platforms");
        for name in [
            "own/z.swift",
            "own/c.swift",
            "own/not.txt",
            "motion-host-shared/a.swift",
        ] {
            let path = base.join(name);
            fs::create_dir_all(path.parent().expect("parent")).expect("create");
            fs::write(path, "").expect("file");
        }
        assert_eq!(
            sources(root.path(), "own").expect("sources"),
            ["own/c.swift", "own/z.swift", "motion-host-shared/a.swift"]
                .map(|name| base.join(name))
        );
    }
    #[test]
    fn row_output_keeps_group_order_and_compact_nested_fields() {
        let (source, groups, more): (Raw, Fields, Fields) =
            serde_json::from_str(r#"["x",{"z":[{"b":1,"a":2},true],"a":[]},{"times":[1,2]}]"#)
                .expect("request");
        assert_eq!(
            rows(source, groups, more).expect("rows"),
            r#"{"source": "x",
"times": [1,2],
"z": [
{"b":1,"a":2},
true
],
"a": [

]}
"#
        );
    }
    #[cfg(unix)]
    #[test]
    fn uneven_round_robin_reassembles_host_order_and_joins_failures() {
        let folder = tempfile::tempdir().expect("target");
        let options = |alone| Options {
            folder: folder.path().into(),
            alone,
            held: serde_json::Value::Bool(false),
        };
        let cases = || {
            (0..17)
                .map(|i| serde_json::value::to_raw_value(&i).expect("case"))
                .collect()
        };
        // A successful no-op executable leaves the input rows as its response.
        let found =
            shown(Path::new("/usr/bin/true"), "cases", cases(), options(false)).expect("run");
        assert_eq!(
            serde_json::to_string(&found).expect("cases"),
            "[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]"
        );
        assert_eq!(
            fs::read_to_string(folder.path().join("cases-4.json")).expect("part"),
            r#"{"cases":[4,10,16]}"#
        );
        assert!(shown(Path::new("/usr/bin/false"), "bad", cases(), options(false)).is_err());
        assert!(
            shown(Path::new("missing-host"), "empty", vec![], options(false))
                .expect("no shards")
                .is_empty()
        );
        assert!(shown(Path::new("missing-host"), "empty", vec![], options(true)).is_err());
    }
}
