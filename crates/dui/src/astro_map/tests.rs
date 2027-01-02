use super::*;

#[test]
fn astro_detection_uses_package_or_config_and_pages() {
    let dir = tempfile::tempdir().expect("tempdir");
    assert!(!is_astro_project(dir.path()));
    fs::create_dir_all(dir.path().join("src/pages")).expect("pages");
    fs::write(
        dir.path().join("package.json"),
        r#"{"dependencies":{"astro":"^7.0.0"}}"#,
    )
    .expect("package");
    assert!(is_astro_project(dir.path()));
}

#[test]
fn a_link_the_graph_already_has_is_not_added_again() {
    let mut graph = json!({"edges": [
        {"source": "route:/", "target": "route:/about", "kind": "linksTo", "selector": "a.nav"},
    ]});
    let routes = [
        json!({"route": "/", "links": ["/about", "/about", "/", "/missing"]}),
        json!({"route": "/about", "links": ["/"]}),
    ];
    link_routes(&mut graph, &routes);
    let links: Vec<_> = graph["edges"]
        .as_array()
        .expect("edges")
        .iter()
        .map(|edge| (&edge["source"], &edge["target"]))
        .collect();
    assert_eq!(
        json!(links),
        json!([["route:/", "route:/about"], ["route:/about", "route:/"]])
    );
    assert_eq!(graph["edges"][0]["selector"], "a.nav");
}

fn write(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(path, body).expect("write");
}

fn html(heading: &str, extra: &str) -> String {
    format!(
        "<!doctype html><html><head><title>Document</title></head><body><main><h1>{heading}</h1>{extra}</main><footer>Shared footer phrase</footer></body></html>"
    )
}

struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        write(
            &root.join("package.json"),
            r#"{"dependencies":{"astro":"^7.0.0"}}"#,
        );
        write(
            &root.join("src/layouts/Base.astro"),
            "<html><body><main><slot /></main><footer>Shared footer phrase</footer></body></html>\n",
        );
        write(
            &root.join("src/pages/index.astro"),
            "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba</h1><a href=\"/blog\">Blog</a></Base>\n",
        );
        write(
            &root.join("src/pages/blog/index.astro"),
            "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Blog index</h1><a href=\"/blog/post\">Post</a></Base>\n",
        );
        write(
            &root.join("src/pages/blog/post.astro"),
            "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Post title</h1><p>Post body</p></Base>\n",
        );
        write(
            &root.join("src/pages/about.astro"),
            "---\nconst title = \"About title\";\n---\n<h1>{title}</h1>\n",
        );
        write(
            &root.join("src/pages/[slug].astro"),
            "<h1>Dynamic title</h1>\n",
        );
        write(&root.join("src/pages/notes.md"), "# Notes heading\n");
        write(&root.join("src/styles/site.css"), "body { color: #111; }\n");
        write(
            &root.join("dist/index.html"),
            &html("Mingalaba", "<a href=\"/blog\">Blog</a>"),
        );
        write(
            &root.join("dist/blog/index.html"),
            &html("Blog index", "<a href=\"/blog/post\">Post</a>"),
        );
        write(
            &root.join("dist/blog/post/index.html"),
            &html("Post title", "<p>Post body</p>"),
        );
        write(
            &root.join("dist/about/index.html"),
            &html("About title", ""),
        );
        Self { dir }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn set(&self, relative: &str, body: &str) {
        write(&self.path().join(relative), body);
    }
}

fn open(project: &Path, state: Option<&Value>) -> AstroExtraction {
    extract(project, state).unwrap_or_else(|(_, error)| panic!("extract failed: {error}"))
}

fn paths_of(model: &SourceModel) -> BTreeSet<String> {
    model.files.iter().map(|file| file.path.clone()).collect()
}

fn assert_partition(hot: &HotAstro) {
    let parsed: BTreeSet<_> = hot.parsed.iter().cloned().collect();
    let reused: BTreeSet<_> = hot.reused.iter().cloned().collect();
    assert!(
        parsed.is_disjoint(&reused),
        "parsed and reused overlap: {parsed:?} {reused:?}"
    );
    let mut union = parsed.clone();
    union.extend(reused.iter().cloned());
    assert_eq!(union, paths_of(&hot.model));
}

fn assert_full(project: &Path, state: &Value, hot: &HotAstro) {
    assert!(
        hot.reused.is_empty(),
        "project-wide extract reused {:?}",
        hot.reused
    );
    assert_eq!(hot.model, open(project, Some(state)).model);
    assert_partition(hot);
}

fn find_element<'a>(node: &'a Node, tag: &str) -> Option<&'a Element> {
    if let Node::Element(element) = node
        && element.tag == tag
    {
        return Some(element);
    }
    node.children()
        .into_iter()
        .find_map(|child| find_element(child, tag))
}

#[test]
fn static_html_artifact_carries_class_and_built_css_evidence() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    write(
        &root.join("package.json"),
        r#"{"dependencies":{"astro":"^7.0.0"}}"#,
    );
    write(
        &root.join("src/pages/index.astro"),
        "<main>Evidence</main>\n",
    );
    write(
        &root.join("dist/assets/site.css"),
        ".shell { max-width: 42rem; margin-left: auto; margin-right: auto; } .icon { width: 24px; height: 24px; }\n",
    );
    std::fs::create_dir_all(root.join("dist/images")).unwrap();
    std::fs::write(
        root.join("dist/images/dot.png"),
        b"\x89PNG\r\n\x1a\n0123456789",
    )
    .unwrap();
    let document = "<!doctype html><html class=\"light\" lang=\"en\"><head><script>document.documentElement.setAttribute(\"class\", window.theme);</script><link rel=\"stylesheet\" href=\"/assets/site.css\"></head><body class=\"page\"><p>é😀😀</p><main class=\"shell\" style=\"padding-left: 4px\"><svg class=\"icon\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\"><defs><linearGradient id=\"gradient\" gradientUnits=\"userSpaceOnUse\" xlink:href=\"#base\" xml:space=\"preserve\"/></defs><path d=\"M0 0h24v24H0z\"/></svg><img src=\"images/dot.png\" width=\"1\" height=\"1\" alt=\"\"><h1>Evidence</h1></main></body></html>";
    write(&root.join("dist/index.html"), document);

    let extracted = open(root, None);
    let model = &extracted.model;
    let cascade = model.built_css_cascade.as_ref().expect("built CSS cascade");
    assert!(
        cascade.rules.iter().any(|rule| rule.selector == ".shell"),
        "missing .shell rule in {cascade:#?}"
    );
    let css = model
        .files
        .iter()
        .find(|file| file.path == "dist/assets/site.css")
        .expect("CSS source file");
    assert_eq!(css.language, Language::Css);
    let html = model
        .files
        .iter()
        .find(|file| file.path == "dist/index.html")
        .expect("HTML source file");
    assert_eq!(html.imports, vec!["dist/assets/site.css".to_owned()]);

    let component = model
        .components
        .iter()
        .find(|component| component.id == "astro:/")
        .expect("index component");
    let main = find_element(&component.root, "main").expect("main element");
    assert!(
        matches!(main.props.get("class"), Some(Expr::Literal { value }) if value == "shell"),
        "class prop missing: {:?}",
        main.props
    );
    let main_byte_offset = document.find("<main").expect("main byte offset");
    assert_eq!(
        main.location.start as usize, main_byte_offset,
        "location start must be a UTF-8 byte offset"
    );
    assert_eq!(
        main.location.column as usize,
        document[..main_byte_offset].chars().count() + 1,
        "location column must count Unicode scalar values"
    );
    assert!(
        !main.style.iter().any(|declaration| {
            declaration.from.syntax == dui_core::source_model::StyleSyntax::Stylesheet
        }),
        "stylesheet declarations must stay in the shared cascade: {:?}",
        main.style
    );
    assert!(
        main.style.iter().any(|declaration| {
            declaration.property == dui_core::source_model::StyleProperty::PaddingStart
                && declaration.from.syntax == dui_core::source_model::StyleSyntax::Inline
        }),
        "inline padding evidence missing: {:?}",
        main.style
    );
    let svg = find_element(&component.root, "svg").expect("SVG element");
    assert!(
        matches!(svg.props.get("class"), Some(Expr::Literal { value }) if value == "icon"),
        "SVG class prop missing: {:?}",
        svg.props
    );
    assert!(
        matches!(svg.props.get("viewBox"), Some(Expr::Literal { value }) if value == "0 0 24 24"),
        "SVG viewBox case missing: {:?}",
        svg.props
    );
    assert!(
        !svg.props.contains_key("viewbox"),
        "lowercase SVG viewbox leaked into the model: {:?}",
        svg.props
    );
    let gradient = find_element(&component.root, "linearGradient").expect("linear gradient");
    for (name, expected) in [
        ("gradientUnits", "userSpaceOnUse"),
        ("xlink:href", "#base"),
        ("xml:space", "preserve"),
    ] {
        assert!(
            matches!(gradient.props.get(name), Some(Expr::Literal { value }) if value == expected),
            "{name} missing: {:?}",
            gradient.props
        );
    }
    assert!(
        !svg.style.iter().any(|declaration| {
            declaration.from.syntax == dui_core::source_model::StyleSyntax::Stylesheet
        }),
        "SVG stylesheet declarations must stay in the shared cascade: {:?}",
        svg.style
    );

    let image = find_element(&component.root, "img").expect("image element");
    assert!(
        matches!(image.props.get("assetSrc"), Some(Expr::Literal { value }) if value.as_str().is_some_and(|text| text.starts_with("asset-"))),
        "image asset reference missing: {:?}",
        image.props
    );

    let document_style = model.document_style.as_ref().expect("document style");
    let html_facts = document_style
        .mount_ancestors
        .iter()
        .find(|facts| facts.tag == "html")
        .expect("html mount facts");
    assert!(html_facts.classes.iter().any(|class| class == "light"));
    let body_facts = document_style
        .mount_ancestors
        .iter()
        .find(|facts| facts.tag == "body")
        .expect("body mount facts");
    assert!(body_facts.classes.iter().any(|class| class == "page"));
}

#[test]
fn unchanged_hot_extract_matches_the_cold_model() {
    let fixture = Fixture::new();
    let cold = open(fixture.path(), None);
    let scanned = extract_hot(fixture.path(), &cold.source_state, &cold.model, None).expect("scan");
    assert!(scanned.parsed.is_empty());
    assert!(!scanned.reused.is_empty());
    assert_eq!(scanned.model, cold.model);
    assert_partition(&scanned);

    let listed = extract_hot(fixture.path(), &cold.source_state, &cold.model, Some(&[]))
        .expect("empty list");
    assert!(listed.parsed.is_empty());
    assert_eq!(listed.model, cold.model);
    assert_eq!(listed.source_state, cold.source_state);
}

#[test]
fn one_page_text_edit_reuses_the_other_routes() {
    let fixture = Fixture::new();
    let cold = open(fixture.path(), None);
    let index = "src/pages/index.astro";
    fixture.set(
        index,
        "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba saved</h1><a href=\"/blog\">Blog</a></Base>\n",
    );
    let changed = [index.to_owned()];
    let hot = extract_hot(
        fixture.path(),
        &cold.source_state,
        &cold.model,
        Some(&changed),
    )
    .expect("page edit");
    assert_eq!(
        hot.parsed,
        vec![
            "dist/index.html".to_owned(),
            "src/pages/index.astro".to_owned()
        ]
    );
    assert!(
        hot.reused
            .iter()
            .any(|path| path == "src/pages/blog/post.astro")
    );
    assert!(
        hot.reused
            .iter()
            .any(|path| path == "dist/blog/post/index.html")
    );
    let warm = open(fixture.path(), Some(&cold.source_state)).model;
    assert_eq!(hot.model, warm);
    let text = hot.model.to_json().expect("json");
    assert!(text.contains("Mingalaba saved"));
    assert!(text.contains("Post title"));
    assert!(text.contains("Blog index"));
    assert_partition(&hot);
    assert_eq!(
        hot.source_state["files"][index]["sha256"],
        cold.source_state["files"][index]["sha256"]
    );

    let scanned = extract_hot(fixture.path(), &cold.source_state, &cold.model, None)
        .expect("startup scan sees the same edit");
    assert_eq!(scanned.parsed, hot.parsed);
    assert_eq!(scanned.model, warm);

    fixture.set(
        index,
        "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba twice</h1><a href=\"/blog\">Blog</a></Base>\n",
    );
    let again = extract_hot(
        fixture.path(),
        &hot.source_state,
        &hot.model,
        Some(&changed),
    )
    .expect("second edit keeps the dist baseline");
    assert_eq!(again.parsed, hot.parsed);
    assert_eq!(
        again.model,
        open(fixture.path(), Some(&cold.source_state)).model
    );
    let text = again.model.to_json().expect("json");
    assert!(text.contains("Mingalaba twice"));
    assert!(!text.contains("Mingalaba saved"));
    assert!(text.contains("Post title"));
}

#[test]
fn shared_structural_and_build_changes_parse_everything() {
    let fixture = Fixture::new();
    let cold = open(fixture.path(), None);
    let state = &cold.source_state;

    fixture.set(
        "src/layouts/Base.astro",
        "<html><body><main><slot /></main><footer>Shared footer changed</footer></body></html>\n",
    );
    let layout = extract_hot(
        fixture.path(),
        state,
        &cold.model,
        Some(&["src/layouts/Base.astro".to_owned()]),
    )
    .expect("layout");
    assert_full(fixture.path(), state, &layout);
    let layout_text = layout.model.to_json().expect("json");
    assert!(layout_text.contains("Shared footer changed"));
    assert!(!layout_text.contains("Shared footer phrase"));
    fixture.set(
        "src/layouts/Base.astro",
        "<html><body><main><slot /></main><footer>Shared footer phrase</footer></body></html>\n",
    );

    fixture.set(
        "src/pages/blog/post.astro",
        "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Post title</h1><p>Post body</p><p>Extra paragraph</p></Base>\n",
    );
    let structural = extract_hot(
        fixture.path(),
        state,
        &cold.model,
        Some(&["src/pages/blog/post.astro".to_owned()]),
    )
    .expect("structural");
    assert_full(fixture.path(), state, &structural);
    assert!(
        structural
            .model
            .to_json()
            .expect("json")
            .contains("intentionally hidden")
    );
    fixture.set(
        "src/pages/blog/post.astro",
        "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Post title</h1><p>Post body</p></Base>\n",
    );

    fixture.set(
        "src/pages/about.astro",
        "---\nconst title = \"About renamed\";\n---\n<h1>{title}</h1>\n",
    );
    let expression = extract_hot(
        fixture.path(),
        state,
        &cold.model,
        Some(&["src/pages/about.astro".to_owned()]),
    )
    .expect("expression");
    assert_full(fixture.path(), state, &expression);
    assert!(
        expression
            .model
            .to_json()
            .expect("json")
            .contains("intentionally hidden")
    );
    assert!(
        !expression
            .model
            .to_json()
            .expect("json")
            .contains("About renamed")
    );
    fixture.set(
        "src/pages/about.astro",
        "---\nconst title = \"About title\";\n---\n<h1>{title}</h1>\n",
    );

    fixture.set("src/pages/[slug].astro", "<h1>Dynamic renamed</h1>\n");
    let dynamic = extract_hot(
        fixture.path(),
        state,
        &cold.model,
        Some(&["src/pages/[slug].astro".to_owned()]),
    )
    .expect("dynamic");
    assert_full(fixture.path(), state, &dynamic);
    fixture.set("src/pages/[slug].astro", "<h1>Dynamic title</h1>\n");

    fixture.set("src/pages/notes.md", "# Notes changed\n");
    let markdown = extract_hot(
        fixture.path(),
        state,
        &cold.model,
        Some(&["src/pages/notes.md".to_owned()]),
    )
    .expect("markdown");
    assert_full(fixture.path(), state, &markdown);
    fixture.set("src/pages/notes.md", "# Notes heading\n");

    fixture.set(
        "src/pages/index.astro",
        "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba</h1><a href=\"/blog\">Journal</a></Base>\n",
    );
    fixture.set(
        "src/pages/blog/index.astro",
        "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Blog index</h1><a href=\"/blog/post\">Entry</a></Base>\n",
    );
    let both = extract_hot(
        fixture.path(),
        state,
        &cold.model,
        Some(&[
            "src/pages/blog/index.astro".to_owned(),
            "src/pages/index.astro".to_owned(),
        ]),
    )
    .expect("two pages");
    assert_full(fixture.path(), state, &both);
    fixture.set(
        "src/pages/index.astro",
        "---\nimport Base from '../layouts/Base.astro';\n---\n<Base><h1>Mingalaba</h1><a href=\"/blog\">Blog</a></Base>\n",
    );
    fixture.set(
        "src/pages/blog/index.astro",
        "---\nimport Base from '../../layouts/Base.astro';\n---\n<Base><h1>Blog index</h1><a href=\"/blog/post\">Post</a></Base>\n",
    );

    fixture.set(
        "dist/blog/post/index.html",
        &html("Post rebuilt", "<p>Post body</p>"),
    );
    let rebuilt = extract_hot(
        fixture.path(),
        state,
        &cold.model,
        Some(&["dist/blog/post/index.html".to_owned()]),
    )
    .expect("dist bytes");
    assert_full(fixture.path(), state, &rebuilt);
    let text = rebuilt.model.to_json().expect("json");
    assert!(text.contains("Post rebuilt"));
    assert!(!text.contains("Post title"));

    let hidden = extract_hot(fixture.path(), state, &cold.model, Some(&[]))
        .expect("empty list still hashes dist");
    assert_eq!(hidden.model, rebuilt.model);
    assert!(hidden.reused.is_empty());
}

#[test]
fn css_and_untouched_paths_reuse_the_previous_model() {
    let fixture = Fixture::new();
    let cold = open(fixture.path(), None);
    fixture.set("src/styles/site.css", "body { color: #222; }\n");
    let css = extract_hot(
        fixture.path(),
        &cold.source_state,
        &cold.model,
        Some(&["src/styles/site.css".to_owned()]),
    )
    .expect("css");
    assert!(css.parsed.is_empty());
    assert_eq!(css.model, cold.model);
    assert_eq!(css.source_state, cold.source_state);
    assert_partition(&css);
}

#[test]
fn a_cold_extract_keeps_the_state_a_warm_one_starts_from() {
    let fixture = Fixture::new();
    let cold = open(fixture.path(), None);
    let reuse = &cold.source_state["reuse"];
    assert_eq!(reuse["clean"], true);
    let routes: Vec<&Value> = reuse["routes"]
        .as_array()
        .expect("kept routes")
        .iter()
        .map(|kept| &kept["route"])
        .collect();
    assert_eq!(json!(routes), json!(["/", "/about", "/blog", "/blog/post"]));

    let warm = open(fixture.path(), Some(&cold.source_state));
    assert_eq!(warm.model, cold.model);
    assert_eq!(warm.source_state, cold.source_state);
}

/// The nodes as `tag(children)` and quoted text, for pages a browser would repair.
fn outline(node: &Node) -> String {
    let inside: Vec<String> = node.children().into_iter().map(outline).collect();
    match node {
        Node::Element(element) => format!("{}({})", element.tag, inside.join(" ")),
        Node::Text(text) => text
            .parts
            .iter()
            .filter_map(literal_attribute)
            .map(|text| format!("{text:?}"))
            .collect(),
        _ => inside.join(" "),
    }
}

#[test]
fn a_malformed_page_keeps_the_nesting_it_has_written() {
    // Expected outlines come from the JavaScript extractor this module replaced.
    for (html, expected) in [
        ("<p>a<p>b</p>c", r#"p("a" p("b") "c")"#),
        ("<div>a</span></DIV >b", r#"div("a") "b""#),
        ("a < b <3 <b title='>'>c", r#""a " b("c")"#),
        ("<br>a<img src=x/>b", r#"br() "a" img() "b""#),
        ("<i data-a=\"x>y\"/>a<!-- <b> -->b<!--", r#"i() "a" "b""#),
        ("<div><script>a</b></SCRIPT\n>c<style>d", r#"div("c")"#),
        (
            "<svg><FOREIGNOBJECT><SVG/><lineargradient>",
            "svg(foreignObject(svg() lineargradient()))",
        ),
        ("<head><title>t</title></head><p>a", r#"p("a")"#),
        ("<p>x</p><body>a</body>b", r#""a""#),
        (
            "&lt;&#65;&#x42;&#12AB;&#AB;&#xD83D;&#xDE00;&bull;",
            r#""<AB\u{c}&#AB;😀&bull;""#,
        ),
    ] {
        let (nodes, _) = built_page::read(html, "dist/index.html", "astro:/").expect("page");
        let nodes: Vec<String> = nodes.iter().map(outline).collect();
        assert_eq!(nodes.join(" "), expected, "{html}");
    }
}

#[test]
fn a_reference_without_text_fails_only_where_it_is_shown() {
    let read = |html: &str| built_page::read(html, "dist/index.html", "astro:/");
    assert!(read("<p>&#xD800;</p>").is_err());
    assert!(read("<head><title>&#xD800;</title></head><p>a</p>").is_ok());
    // No character has this number, so the page cannot be read at all.
    assert!(read("<head><title>&#x110000;</title></head><p>a</p>").is_err());
}

#[test]
fn template_text_is_read_outside_code_and_quotes() {
    let texts = |source: &str| -> Vec<String> {
        template::static_texts(source)
            .expect("template")
            .into_iter()
            .map(|text| text.expect("text"))
            .collect()
    };
    assert_eq!(
        texts(
            "---\nconst a = \"<b>\";\n---\n<Card a={x > 1} title=\"A  tip\">One {\"}<i>\"} two&nbsp;</Card>"
        ),
        ["One", "two", "A tip"]
    );
    assert_eq!(texts("---\nopen\n<p>a</p>"), ["--- open", "a"]);
    assert_eq!(texts("a<!-- b=\"c\" -->d<p title='e'"), ["a", "d", "e"]);
}

#[test]
fn a_parameter_page_stands_for_the_routes_it_matches_best() {
    let pages = pages::Pages::new(
        [
            "src/pages/[...all].astro",
            "src/pages/blog/[slug].astro",
            "src/pages/blog/index.astro",
            "src/pages/docs/[v]/intro.MD",
        ]
        .map(str::to_owned)
        .into(),
    );
    for (route, source) in [
        ("/", "src/pages/[...all].astro"),
        ("/blog", "src/pages/blog/index.astro"),
        ("/blog/a", "src/pages/blog/[slug].astro"),
        ("/blog/a/b", "src/pages/[...all].astro"),
        ("/docs/v1/intro", "src/pages/docs/[v]/intro.MD"),
    ] {
        assert_eq!(pages.source(route), Some(source), "{route}");
    }
}

/// A project that was only installed: pages, and no build.
fn installed() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    write(
        &root.join("package.json"),
        r#"{"dependencies":{"astro":"^7.0.0"}}"#,
    );
    write(
        &root.join("astro.config.mjs"),
        "export default defineConfig({ site: 'https://a.example' });",
    );
    write(&root.join("src/pages/index.astro"), "<h1>Home</h1>");
    write(&root.join("src/pages/about.md"), "# About");
    write(&root.join("src/pages/rss.xml.ts"), "export const GET = 1;");
    write(
        &root.join("src/pages/tags/[tag].astro"),
        "---\nexport const getStaticPaths = () => tags();\n---\n<h1>Tag</h1>",
    );
    write(&root.join("src/pages/shop/[id].astro"), "<h1>Article</h1>");
    write(&root.join("src/pages/_parts/Card.astro"), "<p>Card</p>");
    dir
}

fn build(root: &Path, pages: &[&str]) {
    for page in pages {
        write(&root.join("dist").join(page), &html(page, ""));
    }
}

fn screens(model: &SourceModel) -> Vec<&str> {
    model.screens.iter().map(|s| s.id.as_str()).collect()
}

const SOURCE_SCREENS: [&str; 4] = [
    "route:/about",
    "route:/",
    "route:/shop/:id",
    "route:/tags/:tag",
];

#[test]
fn without_a_build_the_screens_come_from_the_page_files() {
    let project = installed();
    let model = source_pages::extract(project.path()).expect("model");
    validate(&model).expect("valid");
    let found: BTreeSet<_> = screens(&model).into_iter().collect();
    assert_eq!(found, SOURCE_SCREENS.into_iter().collect());
    let reason = |id: &str| {
        let screen = model.screens.iter().find(|screen| screen.id == id);
        unread_addresses(&model, screen.expect("screen"))
    };
    let unread = reason("route:/tags/:tag").expect("a reason");
    assert!(unread.contains("getStaticPaths"), "{unread}");
    // The server answers any address of a page without getStaticPaths.
    assert_eq!(reason("route:/shop/:id"), None);
    assert_eq!(reason("route:/about"), None);
    assert_eq!(settings::note(&model.diagnostics), None);
}

#[test]
fn a_setting_that_can_change_routes_is_named_once() {
    let project = installed();
    let config = "export default defineConfig({ base: '/docs', i18n: { locales: ['en'] } });";
    write(&project.path().join("astro.config.mjs"), config);
    let model = source_pages::extract(project.path()).expect("model");
    let note = settings::note(&model.diagnostics).expect("note");
    assert_eq!(note["reason"], "astro.config.mjs: base, i18n");
}

#[test]
fn a_project_without_a_build_and_without_pages_says_what_is_missing() {
    let project = installed();
    let root = project.path();
    assert_eq!(nothing_to_map(root), None);
    fs::remove_dir_all(root.join("src/pages")).expect("no pages");
    let missing = nothing_to_map(root).expect("reason");
    assert!(missing.contains("dist/") && missing.contains("src/pages"));
    let config = "export default defineConfig({ srcDir: './site' });";
    write(&root.join("astro.config.mjs"), config);
    let moved = nothing_to_map(root).expect("reason");
    assert!(moved.contains("sets srcDir"), "{moved}");
    // An empty folder has no page either.
    fs::create_dir_all(root.join("src/pages")).expect("folder");
    assert_eq!(source_pages::extract(root), Err(moved));
}

#[test]
fn an_html_page_with_a_dotted_name_needs_its_own_build_output() {
    let project = tempfile::tempdir().expect("project");
    let root = project.path();
    write(&root.join("src/pages/about.astro"), "<h1>About</h1>");
    write(&root.join("src/pages/about.md.html"), "<h1>Markdown</h1>");
    let first = source_pages::extract(root).expect("pages");
    let check_routes = |model: &SourceModel| {
        let routes: Vec<_> = model
            .screens
            .iter()
            .map(|screen| screen.route.as_deref())
            .collect();
        assert_eq!(routes, [Some("/about"), Some("/about.md")]);
    };
    check_routes(&first);

    build(root, &["about/index.html"]);
    assert!(!source_pages::is_build_complete(root));
    let state = source_pages::state();
    let halfway = extract_hot(root, &state, &first, None).expect("partial build");
    assert_eq!(halfway.model, first);

    build(root, &["about.md.html"]);
    let built = extract_hot(root, &halfway.source_state, &halfway.model, None).expect("build");
    assert_eq!(built.model.extractor.name, "dui-astro-static");
    check_routes(&built.model);
}

#[test]
fn a_build_that_comes_later_brings_all_its_pages() {
    let project = installed();
    let root = project.path();
    let first = source_pages::extract(root).expect("model");
    let state = source_pages::state();
    let saved = |file: &str, previous: &SourceModel| {
        let changed = [file.to_owned()];
        extract_hot(root, &state, previous, Some(&changed)).expect("reload")
    };
    write(&root.join("src/pages/new.astro"), "<h1>New</h1>");
    let edited = saved("src/pages/new.astro", &first);
    assert!(screens(&edited.model).contains(&"route:/new"));
    assert_eq!(edited.source_state, state);

    // The build has written a part of its pages.
    build(root, &["index.html", "tags/a/index.html"]);
    let halfway = saved("dist/index.html", &edited.model);
    assert_eq!(halfway.model, edited.model);

    build(
        root,
        &["about/index.html", "new/index.html", "tags/b/index.html"],
    );
    let built = saved("dist/new/index.html", &halfway.model);
    let found: BTreeSet<_> = screens(&built.model).into_iter().collect();
    let all = ["/", "/about", "/new", "/tags/a", "/tags/b"].map(|route| format!("route:{route}"));
    assert_eq!(found, all.iter().map(String::as_str).collect());
    let cold = open(root, None);
    assert_eq!(built.model, cold.model);
    assert_eq!(built.source_state, cold.source_state);

    // From here on the build decides, also while the next one replaces it.
    fs::remove_dir_all(root.join("dist")).expect("emptied");
    assert!(extract_hot(root, &built.source_state, &built.model, None).is_err());
}
