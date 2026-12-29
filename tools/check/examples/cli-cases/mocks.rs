//! `dui run` and `dui map --capture` answer the fixture's API with the same generated data, and
//! each missing input has its own diagnosis (#428).
use super::{
    Case, Command, Path, PathBuf, Reply, Result, Value, array, env, find, fs, json, link, output,
    read, show, string,
};

const SHELF: &str = "/api/shelf";
const READY: &str = "main[aria-label=Shelf] article:nth-child(3)";
const COVER: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 120 90'%3E%3Crect width='120' height='90' fill='%23222'/%3E%3C/svg%3E";
const TITLES: [&str; 3] = ["title 1", "title 2", "title 3"];

struct Run {
    code: Option<i32>,
    report: Value,
    stderr: String,
}
impl Run {
    fn facts(&self) -> Result<Value> {
        read(Path::new(string(&self.report["output"])).join("facts.json"))
    }
    fn cell(&self) -> &Value {
        &self.report["cells"][0]
    }
    fn succeeded(&self) {
        assert_eq!(self.code, Some(0), "{}\n{}", self.stderr, self.report);
    }
    /// An absent list means that every input was available.
    fn no_diagnosis(&self) {
        let found = self.report.get("mockDiagnostics");
        assert!(found.is_none(), "{found:?}");
    }
    fn diagnosis(&self, code: &str) -> Result<&Value> {
        let found = self.report["mockDiagnostics"].as_array();
        found
            .into_iter()
            .flatten()
            .find(|item| item["code"] == code)
            .ok_or_else(|| format!("missing {code}: {}", self.report["mockDiagnostics"]).into())
    }
    fn limitation(&self, texts: &[&str]) {
        let found = &self.report["screenDiscovery"]["limitations"];
        assert!(
            array(found)
                .iter()
                .any(|limit| texts.iter().all(|text| string(limit).contains(text))),
            "missing {texts:?}: {found}"
        );
    }
}
fn titles(cell: &Value) -> Vec<&str> {
    array(&cell["observation"]["renderTree"])
        .iter()
        .filter(|node| node["tag"] == "h2")
        .filter_map(|node| node["text"].as_str())
        .collect()
}
fn verified(run: &Run, count: u64) {
    assert_eq!(run.report["coverage"]["verified"], count);
}

struct Apps<'a> {
    c: &'a Case,
    template: PathBuf,
}
impl Apps<'_> {
    fn create(&self, name: &str) -> Result<PathBuf> {
        let app = self.c.dir.path().join(name);
        super::copy(&self.template, &app)?;
        link(
            &self.template.join("node_modules"),
            &app.join("node_modules"),
        )?;
        Ok(app)
    }
    fn dui(&self, app: &Path, home: &str, args: &[&str]) -> Result<Run> {
        let home = self.c.home(home);
        fs::create_dir_all(&home)?;
        let mut command = self.c.command(&[("HOME", &home)], args);
        let out = super::finish(command.current_dir(app), self.c.limit)?;
        let reply = Reply {
            code: out.status.code(),
            stdout: String::from_utf8(out.stdout)?,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        };
        Ok(Run {
            code: reply.code,
            report: reply.json()?,
            stderr: reply.stderr,
        })
    }
    fn map(&self, app: &Path, home: &str) -> Result<Run> {
        self.dui(app, home, &["map", ".", "--capture"])
    }
    fn build(&self, app: &Path, home: &str) -> Result<Run> {
        self.dui(app, home, &["map", ".", "--build-dir", "dist", "--capture"])
    }
}
/// The fixture's manifest with these fields.
fn configure(app: &Path, extra: Value) -> Result {
    let mut manifest = json!({
        "path": "/",
        "widths": [768],
        "readySelector": READY,
        "requiredRequests": [SHELF],
    });
    let fields = manifest.as_object_mut().ok_or("invalid manifest")?;
    for (key, value) in extra.as_object().ok_or("invalid fields")? {
        fields.insert(key.clone(), value.clone());
        if value.is_null() {
            fields.remove(key);
        }
    }
    Ok(fs::write(app.join("dui.json"), manifest.to_string())?)
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let apps = Apps {
        c,
        template: template(c)?,
    };
    let (run, map) = parity(&apps)?;
    let inputs = supported_inputs(&apps)?;
    let generated = map.facts()?["autoMocks"]["generated"][SHELF].take();
    let mut controls = vec![no_sources(&apps)?];
    controls.push(built_app(&apps, &generated)?);
    controls.push(unknown_shape(&apps)?);
    controls.push(dynamic_address(&apps)?);
    controls.push(preload(&apps)?);
    controls.push(malformed(&apps)?);
    let cell = map.cell();
    Ok(json!({
        "ok": true,
        "parity": {
            "runVerified": run.report["coverage"]["verified"],
            "mapVerified": map.report["coverage"]["verified"],
            "sourceFiles": map.facts()?["sourceFiles"],
            "fulfilledMocks": cell["observation"]["fulfilledMocks"],
            "titles": titles(cell),
        },
        "supportedInputsVerified": inputs.report["coverage"]["verified"],
        "negativeControls": controls,
    }))
}

/// One copy of the fixture whose packages the other copies share.
fn template(c: &Case) -> Result<PathBuf> {
    let fixture = env::current_dir()?.join("fixtures/typed-api");
    let app = c.dir.path().join("deps-base");
    super::copy(&fixture, &app)?;
    let modules = fixture.join("node_modules");
    if modules.try_exists()? {
        link(&modules, &app.join("node_modules"))?;
    } else {
        show(
            Command::new("npm")
                .args(["ci", "--silent"])
                .current_dir(&app),
        )?;
    }
    Ok(app)
}

fn parity(apps: &Apps) -> Result<(Run, Run)> {
    let app = apps.create("parity")?;
    let run = apps.dui(&app, "home-run", &["run", ".", "dui.json"])?;
    let map = apps.map(&app, "home-map")?;
    run.succeeded();
    map.succeeded();
    let [run_facts, map_facts] = [run.facts()?, map.facts()?];
    assert_eq!(map_facts["sourceFiles"], json!(["main.tsx"]));
    assert_eq!(map_facts["diagnostics"], json!([]));
    for key in ["sourceFiles", "facts", "autoMocks"] {
        assert_eq!(map_facts[key], run_facts[key], "{key}");
    }
    let generated = &map_facts["autoMocks"]["generated"][SHELF];
    assert!(!generated.is_null(), "{}", map_facts["autoMocks"]);
    map.no_diagnosis();
    let limits = map.report["screenDiscovery"].get("limitations");
    assert!(limits.is_none(), "{limits:?}");
    for report in [&run.report, &map.report] {
        for key in ["planned", "captured", "verified"] {
            assert_eq!(report["coverage"][key], 1, "{key}");
        }
    }
    let [run_cell, map_cell] = [run.cell(), map.cell()];
    for cell in [run_cell, map_cell] {
        assert_eq!(cell["status"], "verified");
        assert_eq!(cell["observation"]["fulfilledMocks"], json!([SHELF]));
        assert_eq!(titles(cell), TITLES);
    }
    let seen = &map_cell["observation"];
    assert_eq!(seen["responses"][SHELF], 200);
    assert_eq!(seen["screenEvidence"]["screenStatus"], "verified");

    // Without a path in dui.json, `dui run` maps the project.
    let app = apps.create("no-path-run")?;
    configure(&app, json!({"path":null}))?;
    let implicit = apps.dui(&app, "home-no-path", &["run", "."])?;
    implicit.succeeded();
    verified(&implicit, 1);
    assert_eq!(
        implicit.cell()["observation"]["fulfilledMocks"],
        json!([SHELF])
    );
    Ok((run, map))
}

/// Responses and CSV samples that the manifest supplies.
fn supported_inputs(apps: &Apps) -> Result<Run> {
    let app = apps.create("supported-inputs")?;
    fs::create_dir_all(app.join("public"))?;
    fs::write(
        app.join("public/catalog.csv"),
        "section,count\nFiction,10\nHistory,20\n",
    )?;
    fs::write(app.join("main.tsx"), include_str!("mocks/catalog.tsx"))?;
    let ready =
        |count: u8| format!("main[aria-label=Shelf][data-csv-rows='2'] article:nth-child({count})");
    configure(
        &app,
        json!({
            "readySelector": ready(3),
            "requiredRequests": [SHELF, "/catalog.csv"],
            "csvMocks": {"/catalog.csv": {
                "sample": "public/catalog.csv",
                "headers": true,
                "labelColumns": [0],
                "valueColumns": [1],
            }},
            "scenarios": [{
                "name": "single-override",
                "mockResponses": {(SHELF): {"books": [
                    {"id":"custom-1","title":"Override Book","cover":COVER,"price":42}
                ]}},
                "readySelector": ready(1),
            }],
        }),
    )?;
    let run = apps.map(&app, "home-inputs")?;
    run.succeeded();
    verified(&run, 2);
    run.no_diagnosis();
    let mocks = &run.facts()?["autoMocks"];
    assert!(!mocks["generated"][SHELF].is_null(), "{mocks}");
    let csv = mocks["csv"]["/catalog.csv"].as_str();
    assert!(csv.is_some_and(|text| !text.is_empty()), "{mocks}");
    for (scenario, books) in [("default", &TITLES[..]), ("case-1", &["Override Book"])] {
        let cell = find(&run.report["cells"], "scenario", scenario);
        let used = array(&cell["observation"]["fulfilledMocks"]).iter();
        assert_eq!(
            super::sorted(used.map(string)),
            [SHELF, "/catalog.csv"],
            "{scenario}"
        );
        assert_eq!(titles(cell), books, "{scenario}");
    }
    Ok(run)
}

fn failed(run: &Run) {
    assert_eq!(run.code, Some(5), "{}", run.stderr);
    verified(run, 0);
}
fn unanswered(run: &Run) {
    failed(run);
    assert_eq!(run.cell()["observation"]["responses"][SHELF], 404);
}

fn no_sources(apps: &Apps) -> Result<Value> {
    let app = apps.create("empty-sources")?;
    configure(&app, json!({"sources":[]}))?;
    let run = apps.map(&app, "home-empty-sources")?;
    unanswered(&run);
    assert_eq!(run.cell()["observation"]["fulfilledMocks"], json!([]));
    assert_eq!(run.facts()?["sourceFiles"], json!([]));
    let found = run.diagnosis("empty-source-files")?;
    assert_eq!(found["fields"], json!(["sources"]));
    assert_eq!(found["paths"], json!([SHELF]));
    run.limitation(&[SHELF]);
    let text = "mock diagnostics: empty-source-files";
    assert!(run.stderr.contains(text), "{}", run.stderr);
    Ok(found["code"].clone())
}

/// A finished build has no compiler, so its responses must be supplied.
fn built_app(apps: &Apps, response: &Value) -> Result<Value> {
    let app = apps.create("build-dir")?;
    output(
        Command::new(app.join("node_modules/.bin/vite"))
            .arg("build")
            .current_dir(&app),
    )?;
    let run = apps.build(&app, "home-build-unmocked")?;
    unanswered(&run);
    let found = run.diagnosis("compiler-mocks-unavailable")?;
    assert_eq!(found["paths"], json!([SHELF]));
    run.limitation(&["compiler: none", SHELF]);

    configure(&app, json!({"mockResponses":{(SHELF):response}}))?;
    let mocked = apps.build(&app, "home-build-mocked")?;
    mocked.succeeded();
    verified(&mocked, 1);
    mocked.no_diagnosis();
    assert_eq!(
        mocked.cell()["observation"]["fulfilledMocks"],
        json!([SHELF])
    );
    Ok(found["code"].clone())
}

/// The response type does not say which fields exist.
fn unknown_shape(apps: &Apps) -> Result<Value> {
    let app = apps.create("unresolved-contract")?;
    fs::write(app.join("main.tsx"), include_str!("mocks/unresolved.tsx"))?;
    let run = apps.map(&app, "home-unresolved")?;
    failed(&run);
    assert_eq!(run.facts()?["autoMocks"]["unresolved"], json!([SHELF]));
    let found = run.diagnosis("unresolved-auto-mock")?;
    assert_eq!(found["paths"], json!([SHELF]));
    Ok(found["code"].clone())
}

/// The source computes the address of the request.
fn dynamic_address(apps: &Apps) -> Result<Value> {
    let app = apps.create("dynamic-fetch")?;
    fs::write(app.join("main.tsx"), include_str!("mocks/dynamic.tsx"))?;
    let run = apps.map(&app, "home-dynamic-fetch")?;
    failed(&run);
    let facts = run.facts()?;
    assert_eq!(facts["sourceFiles"], json!(["main.tsx"]));
    assert_eq!(facts["autoMocks"]["unresolved"], json!([]));
    let found = run.diagnosis("missing-mock-input")?;
    assert_eq!(found["paths"], json!([SHELF]));
    Ok(found["code"].clone())
}

/// Only a Nitro host can load the preload module.
fn preload(apps: &Apps) -> Result<Value> {
    let app = apps.create("mock-preload-vite")?;
    fs::write(app.join("preload.js"), "export {};\n")?;
    configure(&app, json!({"mockPreload":"./preload.js"}))?;
    let run = apps.map(&app, "home-preload")?;
    run.succeeded();
    verified(&run, 1);
    let found = run.diagnosis("unreusable-mock-preload")?;
    assert_eq!(found["fields"], json!(["mockPreload"]));
    Ok(found["code"].clone())
}

/// A broken manifest stops the run. Its mocks are not silently dropped.
fn malformed(apps: &Apps) -> Result<Value> {
    let app = apps.create("malformed-profile")?;
    fs::write(app.join("dui.json"), "{invalid")?;
    let run = apps.map(&app, "home-malformed")?;
    assert_eq!(run.code, Some(2));
    let reason = &run.report["reason"];
    assert!(string(reason).contains("invalid dui.json"), "{reason}");
    Ok(json!("invalid-dui-json-rc2"))
}
