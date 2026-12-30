//! Map static HTML and check the archive that the Pages demo exports from it.
use super::{
    BTreeSet, Case, Command, Path, Result, Value, array, env, find, fs, json, output, path, read,
    string,
};

fn source_map(c: &Case) -> Result {
    let mapped = c.run(&["map", "fixtures/html-source"])?;
    let run = Path::new(string(&mapped["output"]));
    let model = read(run.join("source-model.json"))?;
    assert!(model["environment"].get("scrollbar").is_none());
    let routes: BTreeSet<_> = array(&model["screens"])
        .iter()
        .filter_map(|screen| screen["route"].as_str())
        .collect();
    for route in ["/", "/about.html", "/#overlay:details-dialog"] {
        assert!(routes.contains(route), "missing {route}: {routes:?}");
    }
    let text = model.to_string();
    for part in [
        r#""tag":"img""#,
        "assetSrc",
        r#""tag":"table""#,
        r#""kind":"present""#,
    ] {
        assert!(text.contains(part), "missing {part}");
    }
    assert!(
        names(run)?
            .iter()
            .any(|name| name.starts_with("asset-") && name.ends_with(".png")),
        "missing content-addressed image"
    );
    Ok(())
}

fn names(dir: &Path) -> Result<BTreeSet<String>> {
    fs::read_dir(dir)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect()
}

/// Whether each button of a component starts hidden, in document order.
fn hidden_buttons(node: &Value, found: &mut Vec<bool>) {
    if node["tag"] == "button" {
        found.push(array(&node["style"]).iter().any(|declaration| {
            declaration["property"] == "display" && declaration["value"]["value"] == "none"
        }));
    }
    match node {
        Value::Array(items) => items.iter().for_each(|item| hidden_buttons(item, found)),
        Value::Object(fields) => fields.values().for_each(|item| hidden_buttons(item, found)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

pub(super) fn check(c: &Case) -> Result<Value> {
    source_map(c)?;
    // The product showcase ships these two pictures, and its export stops without them.
    let pictures = ["tea.svg", "rice.svg"];
    for name in pictures {
        fs::copy(
            Path::new("examples/locale-products/public").join(name),
            c.site.join(name),
        )?;
    }
    let images = pictures.map(|name| format!(r#"<img src="/{name}" alt="">"#));
    let page = format!(
        r#"<!doctype html><html><head><link rel="stylesheet" href="app.css"></head><body><main><a href="about.html">About</a><button class="narrow">Menu</button><button class="wide">Full navigation</button>{}</main></body></html>"#,
        images.concat()
    );
    for name in ["index.html", "about.html"] {
        fs::write(c.site.join(name), &page)?;
    }
    fs::write(
        c.site.join("app.css"),
        ".wide { display:none } @media(min-width:800px) { .wide { display:block } .narrow { display:none } }",
    )?;
    let mapped = c.run(&["map", path(&c.site)])?;
    let run = Path::new(string(&mapped["output"]));
    let original = read(run.join("graph.json"))?;
    let mut report = read(run.join("report.json"))?;
    let locales = json!(["en", "ko"]);
    let tree: Vec<_> = (0..10)
        .map(|i| json!({"id":i.to_string(),"tag":"div","rect":{"x":0,"y":i,"width":10,"height":1}}))
        .collect();
    let tree = json!(tree);
    let mut cells = Vec::new();
    for (route, locale) in [("/", "en"), ("/about.html", "ko")] {
        for width in [390, 1440] {
            cells.push(
                json!({"path":route,"width":width,"locale":locale,"status":"unverified",
                "observation":{"renderTree":tree}}),
            );
        }
    }
    report["locales"] = locales.clone();
    report["screenDiscovery"]["routeStates"] =
        json!({"rows":[{"path":"/"},{"path":"/about.html"}]});
    report["cells"] = json!(cells);
    fs::write(run.join("report.json"), report.to_string())?;

    let exported = c.dir.path().join("locale-products");
    let reply = output(
        Command::new("cargo")
            .args(["run", "--quiet", "--locked", "-p", "dui-check"])
            .args(["--example", "showcase", "--", "export-captured-model"])
            .args([run, &exported, &c.dir.path().join("home")])
            .env("DUI_BIN", &c.binary)
            .current_dir(env::current_dir()?),
    )?;
    let result: Value = serde_json::from_str(reply.lines().last().ok_or("missing export result")?)?;
    assert_eq!(result, json!({"cells":4,"verified":0}));
    let graph = read(exported.join("graph.json"))?;
    for key in ["nodes", "edges"] {
        assert_eq!(graph[key], original[key], "{key}");
    }
    assert_eq!(graph["locales"], locales);
    assert_eq!(graph["screenDiscovery"], report["screenDiscovery"]);
    assert_eq!(graph["expandedModel"], "expanded-model.json");
    let order: Vec<_> = array(&graph["cells"])
        .iter()
        .map(|cell| string(&cell["locale"]))
        .collect();
    assert_eq!(order, ["en", "en", "ko", "ko"]);
    assert_eq!(graph["cells"][0]["renderTree"], tree);
    assert!(graph.get("sourceInputs").is_none());
    let files = names(&exported)?;
    let assets = files
        .iter()
        .filter(|name| name.starts_with("asset-") && name.ends_with(".svg"));
    assert_eq!(assets.count(), 2);
    for name in ["snapshot.json", "browserless-next", "source-inputs.json"] {
        assert!(!files.contains(name), "{name} must not be published");
    }
    assert_eq!(
        graph["viewportModels"],
        json!([
            {"width":390,"height":844,"expandedModel":"expanded-model.json"},
            {"width":1440,"height":920,"expandedModel":"expanded-model-1440x920.json"},
        ])
    );
    for (width, expected) in [(390, [false, true]), (1440, [true, false])] {
        let member = find(&graph["viewportModels"], "width", width);
        let expanded = read(exported.join(string(&member["expandedModel"])))?;
        assert_eq!(expanded["environment"]["scrollbar"]["type"], "overlay");
        assert_eq!(array(&expanded["screens"]).len(), 2);
        for component in array(&expanded["components"]) {
            let mut hidden = Vec::new();
            hidden_buttons(&component["root"], &mut hidden);
            assert_eq!(hidden, expected, "{width}: {}", component["id"]);
        }
    }
    Ok(json!({"status":"ok","exportedCells":4,"nodes":array(&graph["nodes"]).len()}))
}
