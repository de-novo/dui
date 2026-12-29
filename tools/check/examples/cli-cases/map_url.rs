//! A running application needs only its loopback URL and rendered links for a screen map.
use super::{
    Case, Command, Duration, Path, Result, Stdio, Value, array, env, find, fs, hosts, json, path,
    sorted, string, viewer::Running,
};
use std::{
    net::TcpStream,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::sleep,
    time::Instant,
};

fn digest(text: &str) -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(text);
    hash[..8].iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(super) fn check(c: &Case) -> Result<Value> {
    // Addresses that no manifest or earlier run can name.
    let root = path(c.dir.path());
    let routes = ["entry", "second", "third"]
        .map(|label| format!("/{label}-{}", digest(&format!("{root}/{label}"))));
    let revised = Arc::new(AtomicBool::new(false));
    let origin = hosts::origin({
        let (routes, revised) = (routes.clone(), Arc::clone(&revised));
        move |request| {
            let Some(index) = routes.iter().position(|route| *route == request.path) else {
                return hosts::Page::html(404, "");
            };
            let title = title(revised.load(Ordering::Relaxed));
            let next = &routes[(index + 1) % routes.len()];
            hosts::Page::html(
                200,
                format!(r#"<!doctype html><h1>{title} {index}</h1><a href="{next}">Next</a>"#),
            )
        }
    })?;
    // The manifest describes another host. The URL replaces it.
    fs::write(
        c.dir.path().join("dui.json"),
        json!({"host":"vite","surface":"vite","path":"/old-entry","widths":[412],"readySelector":"h1"})
            .to_string(),
    )?;
    let url = format!("{}{}", origin.replace("127.0.0.1", "localhost"), routes[0]);
    let map = |args: &[&str]| -> Result<Value> {
        let mut all = vec!["map"];
        all.extend(args);
        all.push("--capture");
        let mut command = c.command(&[("HOME", root)], &all);
        let text = super::output(command.current_dir(root))?;
        Ok(serde_json::from_str(&text)?)
    };
    let first = map(&["--url", &url])?;
    let cells = array(&first["cells"]);
    assert_eq!(
        sorted(cells.iter().map(|cell| string(&cell["path"]))),
        sorted(routes.iter().map(String::as_str))
    );
    let sources = &first["screenDiscovery"]["sources"];
    assert_eq!(sources[&routes[0]]["kind"], "entry");
    assert_eq!(sources[&routes[2]]["from"], json!(routes[1]));
    let shows = |report: &Value| {
        for cell in array(&report["cells"]) {
            let index = routes.iter().position(|route| cell["path"] == **route);
            let index = index.expect("captured route");
            let expected = format!("{} {index}", title(revised.load(Ordering::Relaxed)));
            let nodes = array(&cell["observation"]["renderTree"]);
            assert!(
                nodes.iter().any(|node| node["text"] == expected),
                "missing {expected}: {nodes:?}"
            );
        }
    };
    shows(&first);
    for cell in cells {
        assert_eq!(cell["width"], 412);
        assert_eq!(cell["status"], "verified");
        let image = Path::new(string(&first["output"])).join(string(&cell["image"]));
        super::png_size(&fs::read(image)?)?;
    }
    revised.store(true, Ordering::Relaxed);
    let updated = map(&[root, "--url", &url])?;
    assert_eq!(array(&updated["cells"]).len(), cells.len());
    shows(&updated);
    let remote = [
        "map",
        root,
        "--url",
        "http://example.com/start",
        "--capture",
    ];
    c.expect(&[("HOME", root)], &remote, 2)?;
    let router = vite_router(c)?;
    Ok(json!({"pages":routes.len(),"width":cells[0]["width"],"router":router}))
}
fn title(revised: bool) -> &'static str {
    if revised { "Revised page" } else { "Page" }
}

/// An application whose plugin serves its configuration renders only on its own dev server.
/// The map of that server still reads the router, including a route that no link reaches. The
/// built-in host renders nothing, and the report says why.
fn vite_router(c: &Case) -> Result<Value> {
    let toggle = env::current_dir()?.join("fixtures/toggle");
    let app = c.dir.path().join("router-app");
    fs::create_dir_all(app.join("src"))?;
    super::link(
        &toggle.join("node_modules").canonicalize()?,
        &app.join("node_modules"),
    )?;
    for (file, value) in [
        (
            "package.json",
            json!({
                "name": "router-app",
                "private": true,
                "type": "module",
                "dependencies": {"react":"19.2.8","react-dom":"19.2.8"},
                "devDependencies": {"vite":"8.3.8","typescript":"7.1.2"},
            }),
        ),
        (
            "tsconfig.json",
            json!({
                "compilerOptions": {
                    "target": "ES2022",
                    "lib": ["ES2022", "DOM"],
                    "module": "ESNext",
                    "moduleResolution": "Bundler",
                    "jsx": "react-jsx",
                    "strict": true,
                    "skipLibCheck": true,
                    "paths": {"react-router":["./src/mini-router.tsx"]},
                },
                "include": ["src"],
            }),
        ),
        ("dui.json", json!({"widths":[412],"readySelector":"h1"})),
    ] {
        fs::write(app.join(file), value.to_string())?;
    }
    for (file, text) in [
        ("vite.config.ts", include_str!("map-url/vite.config.ts")),
        ("index.html", include_str!("map-url/index.html").trim_end()),
        (
            "src/mini-router.tsx",
            include_str!("map-url/mini-router.tsx"),
        ),
        ("src/main.tsx", include_str!("map-url/main.tsx")),
    ] {
        fs::write(app.join(file), text)?;
    }
    // Cells that are not verified make dui exit with an error and still print the report.
    let map = |extra: &[&str]| {
        let mut args = vec!["map", path(&app)];
        args.extend(extra);
        args.push("--capture");
        c.execute(&[("HOME", path(c.dir.path()))], &args)?.json()
    };
    let built_in = map(&[])?;
    let discovery = &built_in["screenDiscovery"];
    assert_eq!(
        discovery["devServer"]["configureServer"],
        json!(["runtime-config"])
    );
    let hint = string(&discovery["devServerHint"]);
    let text = "configureServer middleware (runtime-config)";
    assert!(hint.contains(text), "{hint}");
    let cells = array(&built_in["cells"]);
    assert!(
        cells.iter().all(|cell| cell["status"] != "verified"),
        "the built-in host renders nothing: {cells:?}"
    );

    let (_server, url) = dev_server(&app)?;
    let live = map(&["--url", &url])?;
    let discovery = &live["screenDiscovery"];
    assert_eq!(discovery["mode"], "router+links");
    assert!(discovery.get("devServerHint").is_none(), "{discovery}");
    let cells = array(&live["cells"]);
    let mut routes = sorted(cells.iter().map(|cell| string(&cell["path"])));
    routes.dedup();
    assert_eq!(routes, ["/", "/orders", "/settings/billing"]);
    for cell in cells {
        assert_eq!(cell["status"], "verified", "{cell}");
    }
    let billing = find(&live["cells"], "path", "/settings/billing");
    let text = string(&billing["observation"]["text"]);
    assert!(text.contains("OMS billing"), "{text}");
    Ok(json!({"routes":routes.len(),"mode":discovery["mode"]}))
}
/// Start the application's own Vite and wait until it accepts connections.
fn dev_server(app: &Path) -> Result<(Running, String)> {
    let port = hosts::free_port()?;
    let mut server = Running(
        Command::new(app.join("node_modules/.bin/vite"))
            .args(["--host", "127.0.0.1", "--strictPort", "--logLevel", "error"])
            .args(["--port", &port.to_string()])
            .current_dir(app)
            .stdin(Stdio::null())
            .spawn()?,
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        if let Some(status) = server.0.try_wait()? {
            return Err(format!("Vite exited with {status}").into());
        }
        ensure!(Instant::now() < deadline, "Vite did not start");
        sleep(Duration::from_millis(50));
    }
    Ok((server, format!("http://127.0.0.1:{port}/")))
}
