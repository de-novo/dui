//! Source inputs of a project travel through `dui map --entry`, the archive and the model of the
//! running viewer server, which follows source edits. No browser starts.
use super::{
    Case, Duration, Path, Result, copy, env, fs, json, path, read,
    reload::{Server, poll, ready, revision},
    string,
};

const ENTRY: [&str; 2] = ["--entry", "src/App.tsx"];

pub(super) fn check(c: &Case) -> Result<super::Value> {
    copy(&env::current_dir()?.join("fixtures/source-model"), &c.site)?;
    let probe = c.site.join("src/ScopeProbe.tsx");
    let probe_source = include_str!("source-inputs/ScopeProbe.tsx");
    fs::write(&probe, probe_source)?;
    let orders = c.site.join("src/Orders.tsx");
    let source = fs::read_to_string(&orders)?.replacen("</main>", "<ScopeProbe/></main>", 1);
    let source = format!("import {{ScopeProbe}} from \"./ScopeProbe\";\n{source}");
    fs::write(&orders, &source)?;
    let inputs = include_str!("source-inputs/inputs.json");
    fs::write(c.site.join("inputs.json"), inputs)?;
    c.manifest(json!({"sourceInputs":"inputs.json"}))?;

    let mapped = c.run(&["map", path(&c.site), ENTRY[0], ENTRY[1]])?;
    let archive = Path::new(string(&mapped["output"]));
    for name in ["graph.json", "report.json"] {
        let file = read(archive.join(name))?;
        assert_eq!(file["sourceInputs"], "source-inputs.json", "{name}");
    }
    let saved = archive.join("source-inputs.json");
    let slots = "/states/populated/slots";
    let expected: super::Value = serde_json::from_str(inputs)?;
    let expected = expected.pointer(slots).ok_or("no slots in the fixture")?;
    assert_eq!(read(&saved)?.pointer(slots), Some(expected));
    let before = fs::read(&saved)?;

    let bad = c.dir.path().join("bad-project");
    copy(&c.site, &bad)?;
    let unknown = json!({"states":{"populated":{"slots":{"missing#Nope.value":1}}}});
    fs::write(bad.join("inputs.json"), unknown.to_string())?;
    let reply = c.at("bad-home", &[], &["map", path(&bad), ENTRY[0], ENTRY[1]], 2)?;
    let printed = reply.stderr + &reply.stdout;
    assert!(printed.contains("slot keys do not exist"), "{printed}");

    let server = Server::start(
        &mut c.command(&[], &["open", path(archive), "--no-open"]),
        Duration::from_secs(30),
    )?;
    // Wait for a model that is newer than the revision and contains every text.
    let published = |after: i64, texts: &[&str]| {
        poll(
            Duration::from_secs(30),
            Duration::from_millis(40),
            &format!("no model with {texts:?}"),
            || server.latest(),
            |hot| {
                let text = hot.to_string();
                Ok(hot["status"] == "ok"
                    && ready(hot)?
                    && revision(hot)? > after
                    && texts.iter().all(|part| text.contains(part)))
            },
        )
    };
    let first = revision(&published(-1, &[])?)?;
    let edit = |file: &Path, source: &str, from: &str, to: &str| -> Result {
        assert!(source.contains(from), "no {from} in {}", file.display());
        Ok(fs::write(file, source.replacen(from, to, 1))?)
    };
    edit(&probe, probe_source, "inner-scope", "inner-updated")?;
    published(first, &["inner-updated"])?;
    edit(&orders, &source, ">Orders</h1>", ">Orders hot input</h1>")?;
    let updated = published(first, &["Orders hot input"])?.to_string();
    assert!(updated.contains("inner-updated"), "{updated}");
    assert_eq!(
        fs::read(&saved)?,
        before,
        "a source edit rewrote the archived inputs"
    );
    Ok(json!({"ok":true,"archiveInputs":true,"hotFixtureRetained":true}))
}
