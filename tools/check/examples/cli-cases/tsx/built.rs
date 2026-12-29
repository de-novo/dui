//! Styles from finished stylesheets. The extractor receives only the built artifact.
use super::*;
use crate::{Command, PathBuf, env, output};

/// Neutral property, computed CSS property and its value on each of the three cards.
const CARD: [(&str, &str, [&str; 3]); 29] = [
    ("gap", "gap", ["6px", "1px", "8px"]),
    (
        "color",
        "color",
        ["rgb(18, 52, 86)", "rgb(34, 68, 102)", "rgb(51, 85, 119)"],
    ),
    (
        "background",
        "background-color",
        [
            "rgb(210, 221, 232)",
            "rgb(196, 213, 230)",
            "rgb(179, 196, 213)",
        ],
    ),
    ("borderColor", "border-top-color", ["rgb(69, 103, 137)"; 3]),
    ("borderWidth", "border-top-width", ["2px", "3px", "4px"]),
    (
        "borderRadius",
        "border-top-left-radius",
        ["7px", "5px", "9px"],
    ),
    ("width", "width", ["160px", "140px", "120px"]),
    ("height", "height", ["90px", "80px", "70px"]),
    ("minWidth", "min-width", ["80px"; 3]),
    ("maxWidth", "max-width", ["220px"; 3]),
    ("minHeight", "min-height", ["40px"; 3]),
    ("maxHeight", "max-height", ["120px"; 3]),
    ("opacity", "opacity", ["0.91", "0.82", "0.73"]),
    ("fontSize", "font-size", ["16px", "14px", "12px"]),
    ("lineHeight", "line-height", ["24px", "20px", "18px"]),
    ("letterSpacing", "letter-spacing", ["1px", "2px", "3px"]),
    ("direction", "flex-direction", ["column", "row", "row"]),
    ("wrap", "flex-wrap", ["wrap"; 3]),
    ("alignItems", "align-items", ["center"; 3]),
    ("justifyContent", "justify-content", ["center"; 3]),
    ("grow", "flex-grow", ["2"; 3]),
    ("paddingTop", "padding-top", ["12px", "10px", "10px"]),
    ("marginTop", "margin-top", ["6px", "4px", "4px"]),
    ("paddingBottom", "padding-bottom", ["12px", "10px", "10px"]),
    ("marginBottom", "margin-bottom", ["6px", "4px", "4px"]),
    (
        "paddingStart",
        "padding-inline-start",
        ["12px", "10px", "10px"],
    ),
    ("marginStart", "margin-inline-start", ["6px", "4px", "4px"]),
    ("paddingEnd", "padding-inline-end", ["12px", "10px", "10px"]),
    ("marginEnd", "margin-inline-end", ["6px", "4px", "4px"]),
];

struct Built<'a> {
    c: &'a Case,
    project: PathBuf,
    /// The stylesheet that the build wrote. Later cases replace its text.
    sheet: String,
}
impl Built<'_> {
    fn model(&self, options: &[&str]) -> Result<Value> {
        let mut args = vec![
            "model",
            path(&self.project),
            "App.tsx",
            "--built-css",
            &self.sheet,
        ];
        args.extend(options);
        self.c.expect(&[("PATH", "")], &args, 0)?.json()
    }
    fn root(&self, options: &[&str]) -> Result<Value> {
        Ok(self.model(options)?["components"][0]["root"].take())
    }
    fn stylesheet(&self, css: &str) -> Result {
        Ok(fs::write(self.project.join(&self.sheet), css)?)
    }
    fn app(&self, tsx: &str) -> Result {
        Ok(fs::write(self.project.join("App.tsx"), tsx)?)
    }
}

pub(super) fn check(c: &Case, verify_render: bool) -> Result {
    let tools = env::current_dir()?.join("fixtures/large-router");
    let vite = tools.join("node_modules/vite/bin/vite.js");
    ensure!(
        vite.try_exists()? && tools.join("node_modules/@tailwindcss/vite").try_exists()?,
        "Expected Vite and @tailwindcss/vite in fixtures/large-router node_modules"
    );
    // The project has to find the installed packages above it.
    let project = tempfile::Builder::new()
        .prefix(".dui-style-")
        .tempdir_in(&tools)?;
    let properties: Vec<_> = CARD.iter().map(|(_, css, _)| css).collect();
    let entry = include_str!("entry.tsx").replace("$PROPERTIES", &json!(properties).to_string());
    for (file, text) in [
        (
            "vite.config.mjs",
            r#"import tw from "@tailwindcss/vite"; export default {base:"./",plugins:[tw()]};"#,
        ),
        ("style.css", include_str!("style.css").trim_end()),
        ("index.html", include_str!("index.html").trim_end()),
        ("entry.tsx", entry.trim_end()),
        ("App.tsx", include_str!("App.tsx").trim_end()),
    ] {
        fs::write(project.path().join(file), text)?;
    }
    output(
        Command::new("node")
            .arg(&vite)
            .arg("build")
            .current_dir(project.path()),
    )?;
    let mut sheets = Vec::new();
    for entry in fs::read_dir(project.path().join("dist/assets"))? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if name.ends_with(".css") {
            sheets.push(format!("dist/assets/{name}"));
        }
    }
    let built = Built {
        c,
        project: project.path().to_owned(),
        sheet: sheets.pop().ok_or("the build wrote no stylesheet")?,
    };
    cards(&built, verify_render)?;
    selectors(&built)?;
    root_attributes(&built)?;
    values(&built)?;
    document(&built)?;
    structure(&built)?;
    shadows(&built)
}

/// A declared value as the browser reports it.
fn computed(value: &Value) -> Result<String> {
    let text = match &value["value"] {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.as_f64().ok_or("invalid number")?.to_string(),
        other @ (Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_)) => {
            return Err(format!("no computed value for {other}").into());
        }
    };
    Ok(match value["kind"].as_str() {
        Some("color") => {
            let channels = text.as_bytes()[1..]
                .chunks(2)
                .map(|pair| Ok(u8::from_str_radix(std::str::from_utf8(pair)?, 16)?.to_string()))
                .collect::<Result<Vec<_>>>()?;
            format!("rgb({})", channels.join(", "))
        }
        Some("length") => text + string(&value["unit"]),
        _ => text,
    })
}

fn cards(built: &Built, verify_render: bool) -> Result {
    let model = built.model(&[])?;
    // Without a width, the media queries leave the padding open.
    assert_eq!(
        value(&model["components"][0]["root"], "paddingTop")["kind"],
        "unresolved"
    );
    let mut models = Models::default();
    models.add("built stylesheet", model);
    models.validate()?;
    let css = built.project.join(&built.sheet);
    for (width, padding) in [(767, 11), (768, 7), (769, 3)] {
        let root = built.root(&["--viewport-width", &width.to_string()])?;
        assert_same(value(&root, "paddingTop"), &length(padding, "px"));
        let cards = array(&root["children"]);
        assert_eq!(cards.len(), 3);
        for (index, card) in cards.iter().enumerate() {
            for (property, _, expected) in &CARD {
                let found: Vec<_> = array(&card["style"])
                    .iter()
                    .filter(|item| item["property"] == *property)
                    .collect();
                let [declaration] = found.as_slice() else {
                    return Err(format!("card {index} {property}: {found:?}").into());
                };
                assert_eq!(
                    computed(&declaration["value"])?,
                    expected[index],
                    "card {index}: {declaration}"
                );
                let from = &declaration["from"];
                if from["syntax"] != "inline" {
                    assert_eq!(from["location"]["file"], built.sheet);
                    assert_eq!(source(&css, &from["location"])?, string(&from["text"]));
                }
            }
        }
        if verify_render {
            render(built, width, padding)?;
        }
    }
    Ok(())
}

/// Opt-in: open the built page in `DUI_CHROMIUM` and compare its computed styles.
fn render(built: &Built, width: u32, padding: u32) -> Result {
    let chrome = env::var_os("DUI_CHROMIUM")
        .ok_or("Set DUI_CHROMIUM to the browser executable for render verification")?;
    let captures = env::var_os("DUI_RENDER_CAPTURE_DIR").map(PathBuf::from);
    let capture = built.project.join(format!("card-{width}.png"));
    let page = url::Url::from_file_path(built.project.join("dist/index.html"))
        .map_err(|()| "invalid page path")?;
    let mut command = Command::new(chrome);
    command
        .args([
            "--headless",
            &format!("--window-size={width},900"),
            "--disable-gpu",
            "--disable-background-networking",
            "--allow-file-access-from-files",
            "--no-first-run",
            "--disable-extensions",
            "--use-mock-keychain",
            "--password-store=basic",
        ])
        .arg(format!(
            "--user-data-dir={}",
            path(&built.project.join("browser-profile"))
        ));
    if captures.is_some() {
        command.arg(format!("--screenshot={}", path(&capture)));
    }
    let dom = output(command.arg("--dump-dom").arg(page.as_str()))?;
    let responsive = format!(r#"<output id="responsive">{width},{padding}px</output>"#);
    assert!(dom.contains(&responsive), "missing {responsive}");
    let measured = dom
        .split_once("<output>")
        .and_then(|(_, rest)| rest.split_once("</output>"))
        .ok_or("missing measured styles")?
        .0;
    let measured: Value = serde_json::from_str(measured)?;
    let expected: Vec<Vec<_>> = (0..3)
        .map(|index| CARD.iter().map(|(_, _, values)| values[index]).collect())
        .collect();
    assert_eq!(measured, json!(expected));
    if let Some(directory) = captures {
        fs::create_dir_all(&directory)?;
        fs::copy(&capture, directory.join(format!("card-{width}.png")))?;
    }
    println!(
        "{}",
        json!({"viewportWidth":width,"renderedCards":3,"propertiesPerCard":CARD.len(),"matched":3 * CARD.len()})
    );
    Ok(())
}

fn selectors(built: &Built) -> Result {
    built.stylesheet(
        "
    .card { gap:7px; color:#123456; width:140px; border-radius:5px; }
    @media (width>=500px) { .card { gap:9px; color:#abcdef; } }
    .card { transform:var(--rotate, ) translateY(1px) }
    .card { border-top-left-radius:2px }
    .sidebar .badge:hover, .notice > strong { width:320px }
  ",
    )?;
    let card = built.root(&[])?["children"][0].take();
    for property in ["color", "gap", "borderRadius"] {
        assert_eq!(value(&card, property)["kind"], "unresolved", "{property}");
    }
    assert_same(value(&card, "width"), &length(140, "px"));

    built.stylesheet(
        "
    .external div { font-size: 30px; }
    main > div { line-height: 20px; width: fit-content; }
    main div { font-size: 14px; }
    div > div { line-height: 90px; }
    .external :is(a, code), [data-missing=yes], #missing, div::before { width: 3px; }
  ",
    )?;
    let card = built.root(&[])?["children"][0].take();
    // An element outside the component could match the more specific class.
    assert_eq!(value(&card, "fontSize")["kind"], "unresolved");
    assert_same(value(&card, "lineHeight"), &length(20, "px"));
    assert_eq!(*value(&card, "width"), keyword("fit"));
    Ok(())
}

fn root_attributes(built: &Built) -> Result {
    built.stylesheet(
        "
    :root[data-mode=night] { --ink: #aabbcc; }
    :root { --ink: #112233; }
    :root[data-mode=day] { --ink: #445566; }
    .card { color: var(--ink); border: 1px solid var(--ink); }
  ",
    )?;
    for (mode, ink) in [
        ("night", "#aabbcc"),
        ("day", "#445566"),
        ("other", "#112233"),
    ] {
        let root = built.root(&["--root-attribute", &format!("data-mode={mode}")])?;
        for property in ["color", "borderColor"] {
            assert_eq!(
                *value(&root["children"][0], property),
                json!({"kind":"color","value":ink}),
                "{mode} {property}"
            );
        }
    }
    let root = built.root(&[])?;
    assert_eq!(value(&root["children"][0], "color")["kind"], "unresolved");
    Ok(())
}

fn values(built: &Built) -> Result {
    built.stylesheet(
        "
    html {font-size:62.5%}
    body {font-size:1.2em}
    main {display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr))}
    @media(max-width:680px){ main {grid-template-columns:minmax(0,1fr)} }
    main {border:2px dashed #aabbcc;border-bottom:4px solid #112233;backdrop-filter:blur(14px);
      background:color-mix(in srgb,#112233 82%,transparent);border-collapse:collapse;text-transform:uppercase;
      vertical-align:top;text-align:left;white-space:pre-wrap}
    main {gap:8px 10px;column-gap:12px;padding:4px min(10px,1vw);padding-block:12px 18px;font-family:system-ui,sans-serif;text-decoration:none}
    div.card { flex:2 0 40%; order:-2; overflow-x:auto; font-size:clamp(30px,5vw,48px) }
  ",
    )?;
    for (width, grid) in [
        (
            390,
            json!([["gridTemplateColumns",
                {"kind":"tracks","tracks":[{"min":{"value":0,"unit":"px"},"max":{"fr":1}}]}]]),
        ),
        (1440, json!([["gridColumnMinimum", length(300, "px")]])),
    ] {
        let model = built.model(&["--viewport-width", &width.to_string()])?;
        let root = &model["components"][0]["root"];
        let tracks: Vec<_> = array(&root["style"])
            .iter()
            .filter(|item| {
                item["property"] == "gridTemplateColumns" || item["property"] == "gridColumnMinimum"
            })
            .map(|item| json!([item["property"], item["value"]]))
            .collect();
        assert_same(&json!(tracks), &grid);
        let card = &root["children"][0];
        for (node, property, expected) in [
            (root, "borderTopStyle", keyword("dashed")),
            (root, "borderBottomStyle", keyword("solid")),
            (root, "borderCollapse", keyword("collapse")),
            (root, "textTransform", keyword("uppercase")),
            (root, "verticalAlign", keyword("top")),
            (root, "textAlign", keyword("left")),
            (root, "whiteSpace", keyword("pre-wrap")),
            (
                root,
                "background",
                json!({"kind":"color","value":"#112233d1"}),
            ),
            (root, "backdropBlur", length(14, "px")),
            (root, "borderBottomWidth", length(4, "px")),
            (root, "borderTopWidth", length(2, "px")),
            (root, "paddingTop", length(12, "px")),
            (root, "paddingBottom", length(18, "px")),
            (root, "fontFamily", keyword("system-ui,sans-serif")),
            (root, "rowGap", length(8, "px")),
            (root, "columnGap", length(12, "px")),
            (card, "shrink", number(0)),
            (card, "grow", number(2)),
            (card, "flexBasis", length(40, "percent")),
            (card, "order", number(-2)),
            (card, "overflowX", keyword("auto")),
            (
                card,
                "fontSize",
                json!({
                    "kind": "unresolved",
                    "text": "font-size:clamp(30px,5vw,48px)",
                    "reason": "Viewport or clamp length is only available as a typed refinement",
                    "refinement": {
                        "kind": "clamp",
                        "min": {"value":30,"unit":"px"},
                        "preferred": {"value":5,"unit":"vw"},
                        "max": {"value":48,"unit":"px"},
                    },
                }),
            ),
        ] {
            let found = value(node, property);
            assert!(
                same(found, &expected),
                "{width} {property}: {found}, expected {expected}"
            );
        }
        for (property, text) in [
            ("paddingStart", "4px min(10px,1vw)"),
            ("textDecorationLine", "none"),
        ] {
            let found = value(root, property);
            assert_eq!(found["kind"], "unresolved", "{property}");
            assert!(string(&found["text"]).contains(text), "{found}");
        }
        let document = &model["documentStyle"];
        assert_same(
            value(&document["root"], "fontSize"),
            &length(62.5, "percent"),
        );
        assert_same(value(&document["body"], "fontSize"), &length(1.2, "em"));
    }
    Ok(())
}

fn document(built: &Built) -> Result {
    built.stylesheet(
        ".card { width: 20vw; }
     html { font-size: 20px; color: #102030; }
     :root { font-size: 18px; }
     html[data-mode=night] { font-size: 22px; }
     html body { font-size: 1.2em; }",
    )?;
    let open = built.model(&[])?;
    let width = value(&open["components"][0]["root"]["children"][0], "width");
    assert_eq!(width["kind"], "unresolved");
    assert_same(&width["refinement"], &length(20, "vw"));
    let body = length(1.2, "em");
    for (mode, size) in [("day", 18), ("night", 22)] {
        let model = built.model(&["--root-attribute", &format!("data-mode={mode}")])?;
        let document = &model["documentStyle"];
        assert_same(value(&document["root"], "fontSize"), &length(size, "px"));
        assert_same(value(&document["body"], "fontSize"), &body);
    }
    // An unknown attribute leaves only the declarations it can change open.
    let document = &open["documentStyle"];
    assert_eq!(value(&document["root"], "fontSize")["kind"], "unresolved");
    assert_eq!(
        *value(&document["root"], "color"),
        json!({"kind":"color","value":"#102030"})
    );
    assert_same(value(&document["body"], "fontSize"), &body);
    Ok(())
}

fn structure(built: &Built) -> Result {
    built.app(
        "export function App(){return <body><table><tbody><tr><td>First</td></tr><tr><td>Last</td></tr></tbody></table></body>}",
    )?;
    built.stylesheet("td {border-bottom:1px solid #123456} tr:last-child td {border-bottom:0}")?;
    let root = built.root(&[])?;
    let rows = &root["children"][0]["children"][0]["children"];
    for (index, width) in [1, 0].into_iter().enumerate() {
        assert_same(
            &value(&rows[index]["children"][0], "borderBottomWidth")["value"],
            &json!(width),
        );
    }

    built.app(
        r#"export function App(){return <><section id="catalog"><aside>Notes</aside></section><footer>End</footer></>}"#,
    )?;
    built.stylesheet(
        "
  #catalog{color:#123456} #catalog aside{letter-spacing:4px}
  section{position:relative;inset:2px 4px 6px;z-index:-3;background-image:radial-gradient(#123456 2px,transparent 2px);background-size:12px 16px}
  section aside{position:sticky;box-shadow:-1px 2px 3px -4px #aabbcc80;border-radius:2px 3px 4px 5px;border-bottom-left-radius:9px}
  ",
    )?;
    let root = built.root(&[])?;
    assert_eq!(root["kind"], "fragment");
    let [section, _] = array(&root["children"]) else {
        return Err("expected a section and a footer".into());
    };
    let aside = &section["children"][0];
    // The last declaration of a property is the one in effect.
    let last = |node: &Value, property: &str| {
        array(&node["style"])
            .iter()
            .rfind(|item| item["property"] == property)
            .and_then(|item| item["value"].get("value"))
            .cloned()
    };
    for (node, property, expected) in [
        (section, "color", json!("#123456")),
        (section, "position", json!("relative")),
        (section, "zIndex", json!(-3)),
        (section, "top", json!(2)),
        (section, "right", json!(4)),
        (section, "bottom", json!(6)),
        (section, "left", json!(4)),
        (section, "dotColor", json!("#123456")),
        (section, "dotRadius", json!(2)),
        (section, "tileWidth", json!(12)),
        (section, "tileHeight", json!(16)),
        (aside, "position", json!("sticky")),
        (aside, "boxShadow", json!("-1px 2px 3px -4px #aabbcc80")),
        (aside, "borderBottomLeftRadius", json!(9)),
        (aside, "borderTopRightRadius", json!(3)),
    ] {
        let found = last(node, property).ok_or_else(|| format!("missing {property}"))?;
        assert!(same(&found, &expected), "{property}: {found}");
    }
    for property in ["letterSpacing", "shadowX"] {
        assert_eq!(last(aside, property), None, "{property}");
    }
    Ok(())
}

fn shadows(built: &Built) -> Result {
    built.app("export function App(){return <button>Go</button>}")?;
    built.stylesheet(
        r#"
@property --ring-offset-shadow{syntax:"*";inherits:false;initial-value:0 0 #0000}
@layer base {
  *{--ring-inset:initial;--ring-shadow:0 0 0 calc(1px + var(--ring-offset-width,0px)) var(--ring-color,currentcolor)}
  button{box-shadow:var(--ring-inset,0 0 #0000), var(--ring-offset-shadow), var(--ring-shadow), var(--main-shadow)}
}
@layer utilities {
  button{--main-shadow:0 1px 2px 0 var(--shadow-color,#0000000d), inset 0 0 0 1px transparent;--shadow-color:initial}
}
"#,
    )?;
    assert_eq!(
        *value(&built.root(&[])?, "boxShadow"),
        keyword(
            "0px 0px #00000000, 0px 0px #00000000, 0px 0px 0px 1px currentcolor, 0px 1px 2px #0000000d, inset 0px 0px 0px 1px #00000000"
        )
    );
    built.app("export function App(){return <><button>Go</button><em>Unknown</em></>}")?;
    built.stylesheet("button{box-shadow:0 1px 2px #0000000d} em{box-shadow:var(--not-defined)}")?;
    let root = built.root(&[])?;
    let [button, unknown] = array(&root["children"]) else {
        return Err("expected two shadow elements".into());
    };
    assert_eq!(
        *value(button, "boxShadow"),
        keyword("0px 1px 2px #0000000d")
    );
    let unknown = value(unknown, "boxShadow");
    assert_eq!(unknown["kind"], "unresolved");
    assert_eq!(unknown["text"], "box-shadow:var(--not-defined)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_values_read_as_computed_ones() {
        for (value, text) in [
            (json!({"kind":"color","value":"#123456"}), "rgb(18, 52, 86)"),
            (length(6.0, "px"), "6px"),
            (number(0.91), "0.91"),
            (keyword("column"), "column"),
        ] {
            assert_eq!(computed(&value).expect("value"), text);
        }
        assert!(computed(&json!({"kind":"unresolved"})).is_err());
    }
}
