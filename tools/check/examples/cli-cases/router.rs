//! Map the large router fixture before and after its build.
use super::{
    BTreeSet, Case, Command, Path, Result, Value, array, copy, env, find, json, output, path, read,
    string,
};

pub(super) struct Map {
    pub report: Value,
    model: Value,
}
fn map(c: &Case, project: &Path, home: &str) -> Result<Map> {
    let home = c.dir.path().join(home);
    let browser = c.dir.path().join("no-browser");
    let report = c
        .expect(
            &[("HOME", path(&home)), ("DUI_CHROMIUM", path(&browser))],
            &["map", path(project)],
            0,
        )?
        .json()?;
    assert_eq!(
        report.get("browser"),
        Some(&Value::Null),
        "the default map must not launch a browser"
    );
    let model = read(Path::new(string(&report["output"])).join("source-model.json"))?;
    Ok(Map { report, model })
}

fn diagnostics<'a>(model: &'a Value, code: &str) -> Vec<&'a Value> {
    array(&model["diagnostics"])
        .iter()
        .filter(|item| item["code"] == code)
        .collect()
}
fn location(diagnostic: &Value) -> &str {
    diagnostic["location"]["file"].as_str().unwrap_or_default()
}

/// The compiler resolved the fixture's own types and imports.
fn compiler(model: &Value) {
    for code in ["parse-error", "unresolved-import"] {
        assert_eq!(diagnostics(model, code), Vec::<&Value>::new(), "{code}");
    }
    for file in ["src/types/index.ts", "src/types/records.ts"] {
        find(&model["files"], "path", file);
    }
    let chrome = find(&model["files"], "path", "src/components/RouteChrome.tsx");
    assert!(
        array(&chrome["imports"]).contains(&json!("src/types/session.d.ts")),
        "expected @/types/session to resolve: {chrome}"
    );
}
/// No CSS file failed to parse or used an unsupported feature.
fn stylesheets(model: &Value) {
    for item in array(&model["diagnostics"]) {
        let code = string(&item["code"]);
        assert!(
            !(code == "parse-error" && location(item).ends_with(".css"))
                && code != "unsupported-stylesheet"
                && code != "unsupported-font-resource",
            "{item}"
        );
    }
}

/// Executed route discovery (#848) needs the fixture's own dependencies.
fn routes(map: &Map) {
    let screens = array(&map.model["screens"]);
    assert_eq!(screens.len(), 36);
    assert_eq!(
        map.report["screenDiscovery"]["routeExecution"],
        json!({"executed":true,"reason":null,"screens":36,"unresolved":0,"redirects":4,"resourceLimit":null})
    );
    let values = |key: &str| -> BTreeSet<_> {
        screens
            .iter()
            .filter_map(|screen| screen[key].as_str())
            .collect()
    };
    let routes = values("route");
    assert!(routes.contains("/login"));
    assert!(values("routeTemplate").contains("/workspace/orders/:orderId"));
    for redirect in ["/home", "/legacy/orders"] {
        assert!(!routes.contains(redirect), "{redirect} is not a screen");
    }
    let screen = |route: &str| find(&map.model["screens"], "route", route);
    // Routed screens name their real leaf component.
    for (route, name) in [
        ("/workspace/reports/analytics", "LazyAnalyticsPage"),
        ("/workspace/settings/api-keys", "LazyApiKeysPage"),
        ("/workspace/admin/audit-log", "LazyAuditLogPage"),
    ] {
        assert_eq!(
            screen(route)["component"],
            format!("src/pages/{name}.tsx#{name}")
        );
    }
    assert_eq!(
        screen("/workspace/reports/analytics")["layoutChain"],
        json!([
            "src/layouts/RootLayout.tsx#RootLayout",
            "src/components/RouteChrome.tsx#SessionGate",
            "src/layouts/WorkspaceLayout.tsx#WorkspaceLayout",
            "src/layouts/ReportsLayout.tsx#ReportsLayout",
            "src/components/RouteChrome.tsx#SessionGate",
        ])
    );
    for component in array(&map.model["components"]) {
        assert!(
            !string(&component["id"]).starts_with("executed-route:"),
            "synthesized {component}"
        );
    }
    assert_eq!(diagnostics(&map.model, "redirect-route").len(), 4);
}

/// A bare workspace `@import` resolves, and build-time CSS stays unresolved.
fn unbuilt(model: &Value) {
    let reason = "stylesheet needs a build";
    assert!(!array(&model["screens"]).is_empty());
    compiler(model);
    assert!(
        diagnostics(model, "unrepresentable-mutation")
            .iter()
            .any(|item| location(item) == "src/components/MetricsChart.tsx"
                && item["location"]["line"].as_u64() > Some(0)),
        "expected a mutation diagnostic naming MetricsChart.tsx"
    );
    find(&model["files"], "path", "packages/tokens/styles.css");
    stylesheets(model);
    let needs = diagnostics(model, "stylesheet-needs-build");
    assert!(
        needs
            .iter()
            .any(|item| location(item) == "src/styles/app.css"),
        "{needs:?}"
    );
    let layout = &find(&model["components"], "name", "RootLayout")["root"];
    assert!(
        layout["style"].as_array().is_none_or(Vec::is_empty),
        "source CSS must not become declarations: {layout}"
    );
    let unresolved = array(&layout["unresolvedStyle"]);
    assert!(
        unresolved.len() >= 3 && unresolved.iter().all(|item| item["reason"] == reason),
        "{unresolved:?}"
    );
    let body = array(&model["documentStyle"]["body"]["style"]);
    assert!(
        !body.is_empty()
            && body.iter().all(|item| {
                item["value"]["kind"] == "unresolved" && item["value"]["reason"] == reason
            }),
        "{body:?}"
    );
}

/// The cascade comes only from the stylesheet the build wrote.
fn built(map: &Map) -> Result<usize> {
    let model = &map.model;
    routes(map);
    compiler(model);
    let rules = array(&model["builtCssCascade"]["rules"]).len();
    assert!(rules > 0, "expected rules from dist/assets/*.css");
    let sheet = &find(&model["diagnostics"], "code", "built-css-files")["message"];
    assert!(
        regex::Regex::new(r"^dist/assets/index-[^/]+\.css$")?.is_match(string(sheet)),
        "{sheet}"
    );
    let parsed: Vec<_> = array(&model["files"])
        .iter()
        .map(|file| &file["path"])
        .filter(|file| string(file).ends_with(".css"))
        .collect();
    assert_eq!(
        parsed,
        [sheet],
        "only built CSS is parsed when a build exists"
    );
    stylesheets(model);
    assert!(diagnostics(model, "stylesheet-needs-build").is_empty());
    let body = array(&model["documentStyle"]["body"]["style"]);
    assert!(
        body.iter().any(|item| item["property"] == "background"
            && item["value"]["kind"] == "color"
            && item["value"]["value"] == "#f8fafc"
            && item["from"]["location"]["file"] == *sheet),
        "{body:?}"
    );
    Ok(rules)
}

/// Build a copy of the fixture and map it in the home `home-built`.
pub(super) fn build(c: &Case) -> Result<Map> {
    let fixture = env::current_dir()?.join("fixtures/large-router");
    // The npm install replaces dependencies anyway, so `copy` leaves them out.
    copy(&fixture, &c.site)?;
    for args in [["ci", "--ignore-scripts"], ["run", "build"]] {
        output(Command::new("npm").args(args).current_dir(&c.site))?;
    }
    map(c, &c.site, "home-built")
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let fixture = env::current_dir()?.join("fixtures/large-router");
    let source = map(c, &fixture, "home-unbuilt")?.model;
    unbuilt(&source);
    let map = build(c)?;
    let rules = built(&map)?;
    Ok(json!({
        "status": "ok",
        "screens": array(&map.model["screens"]).len(),
        "components": array(&source["components"]).len(),
        "unbuiltDiagnostics": array(&source["diagnostics"]).len(),
        "builtCascadeRules": rules,
    }))
}
