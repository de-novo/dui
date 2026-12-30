//! Scan, capture and discover routes with Vite 7, which lacks Vite 8's parser API.
use super::{
    Case, Path, PathBuf, Result, Value, array, env, fs, json, link, path, read, sorted, string,
};

/// A copy of the toggle fixture whose Vite has the bundler API but no parser.
fn project(c: &Case, name: &str, version: &str) -> Result<PathBuf> {
    let fixture = env::current_dir()?.join("fixtures/toggle");
    let installed = fixture.join("node_modules").canonicalize()?;
    let app = c.dir.path().join(name);
    let modules = app.join("node_modules");
    let vite = modules.join("vite");
    fs::create_dir_all(&vite)?;
    for file in [
        "dui.json",
        "hooks.ts",
        "index.html",
        "main.tsx",
        "tsconfig.json",
    ] {
        fs::copy(fixture.join(file), app.join(file))?;
    }
    let mut package = read(fixture.join("package.json"))?;
    package["devDependencies"]["vite"] = json!(version);
    fs::write(app.join("package.json"), package.to_string())?;
    for entry in fs::read_dir(&installed)? {
        let name = entry?.file_name();
        if name != "vite" {
            link(&installed.join(&name), &modules.join(&name))?;
        }
    }
    fs::write(
        vite.join("package.json"),
        json!({
            "name": "vite",
            "version": version,
            "type": "module",
            "exports": {".":"./index.mjs","./package.json":"./package.json"},
        })
        .to_string(),
    )?;
    let real = url::Url::from_file_path(installed.join("vite/dist/node/index.js"))
        .map_err(|()| "invalid Vite path")?;
    fs::write(
        vite.join("index.mjs"),
        format!(
            "import {{ build, createBuilder }} from {};\nexport {{ build, createBuilder }};\n",
            json!(real.as_str())
        ),
    )?;
    Ok(app)
}

struct Routes {
    paths: Vec<String>,
    discovery: Value,
}
fn discover(c: &Case, app: &Path) -> Result<Routes> {
    let report = c.run(&["map", path(app), "--no-execute"])?;
    let discovery = report["screenDiscovery"].clone();
    let sources = discovery["sources"].as_object().ok_or("sources")?;
    let paths = sorted(sources.keys().cloned());
    assert_eq!(discovery["mode"], "router+links");
    assert_eq!(discovery["parseFailures"], json!([]));
    Ok(Routes { paths, discovery })
}

/// React Router routes, layouts and redirects are the same with either parser.
fn react_router(c: &Case, root: &Path) -> Result {
    let app = project(c, "rr-discovery-app", "7.3.1")?;
    fs::write(
        app.join("dui.json"),
        json!({"routeParams":{"id":"42"},
            "scenarios":[{"path":"/extra-standalone","readySelector":"main"}]})
        .to_string(),
    )?;
    fs::create_dir(app.join("src"))?;
    fs::write(app.join("src/router.tsx"), include_str!("vite7/router.tsx"))?;
    let seven = discover(c, &app)?;
    assert_eq!(
        seven.paths,
        [
            "/",
            "/attribute",
            "/billing/invoices",
            "/billing/plans",
            "/extra-standalone",
            "/items",
            "/items/42",
            "/login",
            "/property",
            "/settings",
            "/settings/members/42",
            "/settings/profile",
        ]
    );
    // Layout-only parents and static redirects are not screens. Both stay listed.
    let entries = |key: &str| {
        seven.discovery[key]
            .as_object()
            .ok_or_else(|| format!("missing {key}: {}", seven.discovery))
    };
    assert_eq!(sorted(entries("layouts")?.keys()), ["/billing", "/reports"]);
    let redirects = sorted(
        entries("redirects")?
            .iter()
            .map(|(from, redirect)| (from.as_str(), string(&redirect["to"]))),
    );
    assert_eq!(
        redirects,
        [
            ("/account", "/login"),
            ("/legacy-settings", "/legacy-settings/profile"),
            ("/old-home", "/"),
        ]
    );
    let unresolved = json!(["/items/:missingParam", "/reports/*"]);
    assert_eq!(seven.discovery["unresolved"], unresolved);

    let vite = app.join("node_modules/vite");
    fs::remove_dir_all(&vite)?;
    link(
        &root
            .join("fixtures/toggle/node_modules/vite")
            .canonicalize()?,
        &vite,
    )?;
    let eight = discover(c, &app)?;
    assert_eq!(eight.paths, seven.paths);
    for part in ["unresolved", "layouts", "redirects", "sources"] {
        assert_eq!(eight.discovery[part], seven.discovery[part], "{part}");
    }
    Ok(())
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let root = env::current_dir()?;
    let app = project(c, "vite7-app", "7.3.1")?;
    let config = app.join("dui.json");
    let scan = c.run(&["scan", path(&app), path(&config)])?;
    assert_eq!(scan["versions"]["vite"], "7.3.1");
    assert!(!array(&scan["facts"]).is_empty());
    let out = c.dir.path().join("out-vite7");
    c.run(&["run", path(&app), path(&config), path(&out)])?;
    let report = read(out.join("report.json"))?;
    let coverage = &report["coverage"];
    assert!(coverage["verified"].as_u64() >= Some(4), "{coverage}");
    assert_eq!(coverage["verified"], coverage["renderable"]);

    let routes = app.join("src/routes");
    fs::create_dir_all(&routes)?;
    fs::write(routes.join("orders.tsx"), include_str!("vite7/orders.tsx"))?;
    let discovered = discover(c, &app)?.paths;
    assert_eq!(
        discovered,
        ["/dashboard", "/orders/active", "/orders/archived"]
    );
    react_router(c, &root)?;

    let help = c.expect(&[], &["--help"], 0)?.stdout;
    for command in ["dui map", "dui run", "dui auth login", "dui open"] {
        assert!(help.contains(command), "missing {command}: {help}");
    }

    let app = project(c, "vite6-app", "6.4.0")?;
    let reply = c.expect(&[], &["scan", path(&app), path(&app.join("dui.json"))], 4)?;
    let text = if reply.stdout.is_empty() {
        &reply.stderr
    } else {
        &reply.stdout
    };
    let rejected: Value = serde_json::from_str(text.trim())?;
    assert_eq!(rejected["status"], "unsupported");
    let reason = string(&rejected["reason"]);
    assert!(
        reason.contains("vite requires stable 7.x+; found 6.4.0"),
        "{reason}"
    );
    Ok(json!({
        "status": "ok",
        "vite7Version": scan["versions"]["vite"],
        "verifiedCells": coverage["verified"],
        "discoveredPaths": discovered,
        "vite6Rejected": reason,
    }))
}
