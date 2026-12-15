//! Browserless state planning must preserve correlated build evidence end to end.
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("directory");
    fs::write(file, text).expect("file");
}
fn map(root: &Path, profile: Value) -> Value {
    write(root, "dui.json", &profile.to_string());
    let out = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("map")
        .arg(root)
        .env("HOME", root.parent().expect("isolated home"))
        .env("DUI_CHROMIUM", root.join("absent"))
        .output()
        .expect("dui map");
    assert!(
        out.status.success(),
        "{} {}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let report: Value = serde_json::from_slice(&out.stdout).expect("report");
    assert!(report["browser"].is_null());
    assert!(report.get("sourceModelError").is_none(), "{report}");
    report
}
fn archive(r: &Value, file: &str) -> Value {
    let path = Path::new(r["output"].as_str().expect("output")).join(file);
    serde_json::from_slice(&fs::read(path).expect("archive")).expect("json")
}
const EN: &str = "/en/products/tea";
const KO: &str = "/ko/products/rice";
fn setup(root: &Path) {
    let app = &root.join("shop");
    write(root, "messages/fr.json", r#"{"title":"Outer"}"#);
    write(
        app,
        "messages/en.json",
        r#"{"title":"Products","buy":"Buy"}"#,
    );
    write(app, "messages/ko.json", r#"{"title":"제품"}"#);
    write(
        app,
        "app/[locale]/products/[id]/page.tsx",
        "export default function Products(){return <main/>}",
    );
    write(
        app,
        ".next/app-path-routes-manifest.json",
        r#"{"/[locale]/products/[id]/page":"/[locale]/products/[id]"}"#,
    );
    write(
        app,
        ".next/prerender-manifest.json",
        &json!({
            "version":4,"routes":{
                (KO):{"srcRoute":"/[locale]/products/[id]"},
                (EN):{"srcRoute":"/[locale]/products/[id]"}
            }
        })
        .to_string(),
    );
    for path in [EN, KO, "/ko/products/tea"] {
        write(
            app,
            &format!(".next/server/app{path}.html"),
            &format!("<main>{path}</main>"),
        );
    }
}

#[test]
fn one_built_tuple_per_screen_and_one_locale_per_width() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = &temp.path().join("workspace");
    setup(root);
    let r = map(
        root,
        json!({"host":"next","appRoot":"shop","widths":[390,1440]}),
    );
    let m = archive(&r, "source-model.json");
    let g = archive(&r, "graph.json");
    let inputs = archive(&r, "source-inputs.json");
    assert_eq!(m["screens"].as_array().expect("screens").len(), 2);
    assert_eq!(r["cells"].as_array().expect("cells").len(), 4);
    assert_eq!(
        g["screenDiscovery"]["routeStates"],
        r["screenDiscovery"]["routeStates"]
    );
    assert_eq!(
        r["screenDiscovery"]["routeStates"]["rows"][1]["parameters"],
        json!({"locale":"ko","id":"rice"})
    );
    assert_eq!(r["locales"]["ko"]["missingKeys"], json!(["buy"]));
    for (index, (path, locale)) in [(EN, "en"), (KO, "ko")].iter().enumerate() {
        let screen = &m["screens"][index];
        assert_eq!(screen["route"], *path);
        assert_eq!(
            screen["location"]["file"],
            "shop/app/[locale]/products/[id]/page.tsx"
        );
        let html = inputs["states"]["default"]["execution"]["routeShells"][*path]["html"]
            .as_str()
            .expect("shell");
        assert_eq!(
            fs::read_to_string(Path::new(r["output"].as_str().expect("output")).join(html))
                .expect("shell body"),
            format!("<main>{path}</main>")
        );
        for (offset, width) in [390, 1440].iter().enumerate() {
            let cell = &r["cells"][index * 2 + offset];
            assert_eq!(cell["path"], *path);
            assert_eq!(cell["locale"], *locale);
            assert_eq!(cell["width"], *width);
            assert_eq!(cell["reason"], "not-rendered");
        }
    }
}

#[test]
fn explicit_selection_and_missing_evidence_never_expand_a_cross_product() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = &temp.path().join("workspace");
    setup(root);
    for additional in [json!({"path":KO}), json!({"locales":["ko"]})] {
        let mut profile = json!({"host":"next","appRoot":"shop","widths":[390]});
        profile
            .as_object_mut()
            .expect("profile")
            .extend(additional.as_object().expect("selection").clone());
        let r = map(root, profile);
        assert_eq!(r["cells"].as_array().expect("cells").len(), 1);
        assert_eq!(r["cells"][0]["path"], KO);
        assert_eq!(r["cells"][0]["locale"], "ko");
    }
    fs::remove_file(root.join("shop/.next/prerender-manifest.json"))
        .expect("remove fixture evidence");
    let r = map(root, json!({"host":"next","appRoot":"shop","widths":[390]}));
    let m = archive(&r, "source-model.json");
    assert_eq!(m["screens"][0]["routeTemplate"], "/:locale/products/:id");
    assert!(m["screens"][0].get("route").is_none());
    assert!(r["screenDiscovery"].get("routeStates").is_none());
    assert!(
        r["cells"]
            .as_array()
            .expect("cells")
            .iter()
            .all(|cell| cell["path"] == "/" && cell["status"] == "unverified")
    );
}

#[test]
fn large_prerender_inventory_retains_every_correlated_path_and_shell() {
    use std::collections::BTreeSet;
    let temp = tempfile::tempdir().expect("tempdir");
    let root = &temp.path().join("workspace");
    setup(root);
    let mut pages = json!({});
    let mut expected = BTreeSet::new();
    for id in 0..1000 {
        let lang = if id % 2 == 0 { "en" } else { "ko" };
        let path = format!("/{lang}/products/{id}");
        pages[&path] = json!({"srcRoute":"/[locale]/products/[id]"});
        write(
            root,
            &format!("shop/.next/server/app{path}.html"),
            &format!("<main>{id}</main>"),
        );
        for width in [390, 768, 1440] {
            expected.insert((path.clone(), lang.to_owned(), width));
        }
    }
    write(
        root,
        "shop/.next/prerender-manifest.json",
        &json!({"version":4,"routes":pages}).to_string(),
    );
    let r = map(
        root,
        json!({"host":"next","appRoot":"shop","widths":[390,768,1440]}),
    );
    let cells = r["cells"].as_array().expect("cells");
    assert_eq!(cells.len(), expected.len());
    assert_eq!(r["coverage"]["captured"], 0);
    let screens = archive(&r, "source-model.json");
    let inputs = archive(&r, "source-inputs.json");
    let shells = &inputs["states"]["default"]["execution"]["routeShells"];
    assert_eq!(screens["screens"].as_array().expect("screens").len(), 1000);
    assert_eq!(shells.as_object().expect("shells").len(), 1000);
    assert_eq!(
        r["screenDiscovery"]["routeStates"]["rows"]
            .as_array()
            .expect("evidence")
            .len(),
        1000
    );
    for cell in cells {
        let path = cell["path"].as_str().expect("mapped route");
        assert!(expected.remove(&(
            path.to_owned(),
            cell["locale"].as_str().expect("locale").to_owned(),
            cell["width"].as_u64().expect("width")
        )));
        assert_eq!(cell["reason"], "not-rendered");
    }
    assert!(expected.is_empty());
    for screen in screens["screens"].as_array().expect("screens") {
        let path = screen["route"].as_str().expect("concrete route");
        let file = shells[path]["html"].as_str().expect("staged document");
        let id = path.rsplit('/').next().expect("id");
        assert_eq!(
            fs::read_to_string(Path::new(r["output"].as_str().expect("archive")).join(file))
                .expect("document"),
            format!("<main>{id}</main>")
        );
    }
}
