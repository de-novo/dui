use super::*;

#[test]
fn navigation_keeps_setup_and_click_driven_pages() {
    let temp = tempfile::tempdir().expect("project");
    let root = temp.path();
    fs::write(root.join("package.json"), "{}").expect("package");
    let pages = root.join("src/pages");
    fs::create_dir_all(&pages).expect("pages");
    for (file, source) in [
        (
            "index",
            "<script setup>router.push({name: '/start'})</script><template>Loading</template>",
        ),
        (
            "start",
            r#"<template><button @click="$router.push('/end')">Continue</button></template>"#,
        ),
        ("end", "<script setup>router.replace('/start')</script>"),
        ("layout", "<template><RouterView /></template>"),
    ] {
        fs::write(pages.join(format!("{file}.vue")), source).expect("page");
    }
    let result = discover(root).expect("discovery");
    assert_eq!(result["path"], "/");
    let paths = result["scenarios"]
        .as_array()
        .expect("scenarios")
        .iter()
        .map(|s| &s["path"])
        .collect::<Vec<_>>();
    assert_eq!(paths, ["/end", "/start"]);
    let info = &result["screenDiscovery"];
    assert_eq!(
        info["navigationTargets"]["/"],
        json!({"source":"src/pages/index.vue","to":"/start"})
    );
    assert!(info.get("redirects").is_none());
    assert_eq!(info["navigationTargets"]["/start"]["to"], "/end");
    assert_eq!(info["sources"]["/start"], "src/pages/start.vue");
    assert_eq!(info["layouts"]["/layout"]["source"], "src/pages/layout.vue");
}

#[test]
fn screens_have_the_same_order_in_every_locale() {
    let temp = tempfile::tempdir().expect("project");
    let root = temp.path();
    fs::write(root.join("package.json"), "{}").expect("package");
    fs::create_dir_all(root.join("src/pages")).expect("pages");
    // Czech sorts `ch` after `h`, and most languages sort `Z` after `a`.
    for file in ["hotel", "chat", "about", "Zoo"] {
        fs::write(
            root.join(format!("src/pages/{file}.vue")),
            "<template>x</template>",
        )
        .expect("page");
    }
    let found = discover(root).expect("discovery");
    let model = found["screenDiscovery"]["routeModel"].as_array();
    let paths: Vec<_> = model.expect("model").iter().map(|r| &r["path"]).collect();
    assert_eq!(paths, ["/Zoo", "/about", "/chat", "/hotel"]);
}

#[test]
fn leaf_wins_only_for_parent_and_index() {
    let temp = tempfile::tempdir().expect("project");
    let root = temp.path();
    fs::write(
        root.join("route-map.d.ts"),
        r#"export interface RouteNamedMap {
 '/main': RouteRecordInfo<'/main', '/home', any>
 '/main/': RouteRecordInfo<'/main/', '/home', any>
 '/a': RouteRecordInfo<'/a', '/duplicate', any>
 '/b': RouteRecordInfo<'/b', '/duplicate', any>
 '/c': RouteRecordInfo<'/c', '/duplicate', any>
 '/key': RouteRecordInfo<'/key', '/:id', any>
}"#,
    )
    .expect("map");
    let (_, routes) = routes::generated(root).expect("generated");
    let (paths, missing) = routes::screens(&routes);
    assert_eq!(paths.len(), 1);
    assert_eq!(
        paths["/home"].file.as_deref(),
        Some("src/pages/main/index.vue")
    );
    assert_eq!(missing, ["/duplicate", "/:id"]);
}
fn contains(value: &Value, test: fn(&Value) -> bool) -> bool {
    test(value)
        || match value {
            Value::Array(a) => a.iter().any(|v| contains(v, test)),
            Value::Object(o) => o.values().any(|v| contains(v, test)),
            _ => false,
        }
}

#[test]
#[ignore = "standalone Vue fixture requires npm ci --prefix fixtures/web-frameworks/vue"]
fn table_labels_and_button_name() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let host = fixtures.join("web-frameworks/vue");
    let temp = tempfile::tempdir_in(host).expect("fixture root");
    let root = temp.path();
    let fixture = fixtures.join("vue-table-labels");
    let mut dirs = vec![fixture.clone()];
    while let Some(dir) = dirs.pop() {
        for item in fs::read_dir(dir).expect("fixture") {
            let file = item.expect("entry").path();
            let dest = root.join(file.strip_prefix(&fixture).expect("relative"));
            if file.is_dir() {
                fs::create_dir_all(dest).expect("directory");
                dirs.push(file);
            } else {
                fs::copy(file, dest).expect("copy");
            }
        }
    }
    let model = model::extract(root).expect("model");
    let page = &model["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|c| c["location"]["file"] == "src/pages/index.vue")
        .expect("page")["root"];
    assert!(contains(page, |n| n["kind"] == "index"
        && n["object"]["value"]["q"] == "Waiting for review"
        && n["key"]["path"][0] == "phase"));
    assert!(contains(page, |n| n["tag"] == "button"
        && n["props"]["aria-label"]["value"] == "Review entry"));
    extract_source_model(root).expect("validated model");
}

#[test]
fn invalid_root_cannot_select_the_parent_package() {
    let temp = tempfile::tempdir().expect("project");
    let root = temp.path();
    fs::write(root.join("package.json"), "{}").expect("manifest");
    fs::write(root.join("dui.json"), r#"{"appRoot":42}"#).expect("profile");
    assert!(discover(root).is_err());
    assert!(extract_source_model(root).is_err());
}

#[test]
#[ignore = "standalone Vue fixture requires npm ci --prefix fixtures/web-frameworks/vue"]
fn nested_event_expression_preserves_script_setup() {
    let host = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/web-frameworks/vue");
    let temp = tempfile::tempdir_in(host).expect("fixture");
    let root = temp.path();
    fs::create_dir_all(root.join("src/pages")).expect("pages");
    fs::write(
        root.join("route-map.d.ts"),
        "export interface RouteNamedMap {\n '/': RouteRecordInfo<'/', '/', any>\n}",
    )
    .expect("routes");
    let handler = vec!["flag"; 160].join(" || ");
    let source = format!(
        r#"<script>export default {{}}</script><script setup>const label='setup'</script><template><button @click="{handler}">{{{{label}}}}</button></template>"#
    );
    let source = source
        .replace("<button", &format!("{}<button", "<div>".repeat(70)))
        .replace("</button>", &format!("</button>{}", "</div>".repeat(70)));
    fs::write(root.join("src/pages/index.vue"), source).expect("page");
    let model = model::extract(root).expect("model");
    assert_eq!(model["diagnostics"], json!([]));
    assert!(contains(&model["components"], |n| n["name"] == "label"
        && n["initial"]["value"] == "setup"));
}

#[test]
fn a_model_names_the_compilers_that_the_project_lacks() {
    let temp = tempfile::tempdir().expect("project");
    let model = model::extract(temp.path()).expect("model");
    let codes: Vec<_> = model["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .map(|d| d["code"].as_str())
        .collect();
    assert_eq!(
        codes,
        [
            Some("vue-compiler-unavailable"),
            Some("vue-typescript-unavailable")
        ]
    );
}

#[test]
fn malformed_discovery_paths_are_rejected() {
    let temp = tempfile::tempdir().expect("project");
    let root = temp.path();
    fs::write(root.join("package.json"), "{}").expect("manifest");
    for profile in [
        json!({"mockPreload":42}),
        json!({"storageState":true}),
        json!({"localesDir":[]}),
        json!({"rulePacks":[42]}),
        json!({"rulePacks":"bad"}),
    ] {
        fs::write(root.join("dui.json"), profile.to_string()).expect("profile");
        assert!(discover(root).is_err(), "{profile}");
    }
}

#[test]
fn discovery_and_extraction_resolve_dot_segments_before_reading() {
    let temp = tempfile::tempdir().expect("project");
    let root = temp.path().canonicalize().expect("root");
    let app = root.join("app");
    fs::create_dir_all(app.join("src/pages")).expect("pages");
    fs::write(app.join("package.json"), "{}").expect("package");
    fs::write(app.join("src/pages/index.vue"), "<template>Home</template>").expect("page");
    fs::write(root.join("dui.json"), r#"{"appRoot":"missing/../app"}"#).expect("profile");
    assert_eq!(app_root(&root), app);
    assert_eq!(discover(&root).expect("discovery")["appRoot"], "app");
}
