//! Source models of the committed fixture and of small CSS module and inline style projects.
use super::*;
use crate::env;

const VIEW: &str = "View.tsx";
const SHEET: &str = "View.module.css";

/// The committed fixture must extract to its reference, twice alike.
pub(super) fn reference(c: &Case) -> Result<Value> {
    let fixture = env::current_dir()?.join("fixtures/source-model");
    let mut files = Extractor::new(c, &fixture);
    let entry = "src/App.tsx";
    let first = files.text(entry)?;
    assert_eq!(
        first,
        files.text(entry)?,
        "extraction must be deterministic"
    );
    let model = files.parse(entry, &first)?;
    let reference = read(fixture.join("model.json"))?;
    for key in ["files", "screens", "edges"] {
        assert_same(&model[key], &reference[key]);
    }
    let orders = find(&model["components"], "name", "Orders");
    let slots = &orders["slots"];
    assert_eq!(slots[0]["type"]["item"]["schema"], "src/api.ts#Order");
    assert_eq!(slots[1]["type"]["values"], json!(["all", "open"]));
    let root = &orders["root"];
    let branch = &root["children"][2];
    assert_eq!(branch["on"]["path"], json!(["length"]));
    assert_same(&branch["arms"][0]["when"], &json!({"equals":0}));
    let list = &branch["arms"][1]["children"][0]["children"][0];
    assert_eq!(
        list["key"],
        json!({"kind":"item","list":list["id"],"path":["id"]})
    );
    let row = &list["children"][0];
    assert_eq!(
        row["children"][0]["children"][0]["parts"][0]["list"],
        list["id"]
    );
    assert_same(&value(row, "borderRadius")["value"], &json!(8));
    let unresolved = &row["children"][1]["unresolvedStyle"][0];
    assert_eq!(unresolved["text"], "text-transform: uppercase;");
    assert_eq!(unresolved["location"]["file"], "src/Orders.module.css");
    for node in [root, &root["children"][0]] {
        needs_build(node);
    }
    files.models.validate()?;
    let count = |key: &str| model[key].as_array().map_or(0, Vec::len);
    Ok(json!({
        "screens": count("screens"),
        "components": count("components"),
        "edges": count("edges"),
        "tokens": count("tokens"),
    }))
}

fn needs_build(node: &Value) {
    let unresolved = array(&node["unresolvedStyle"]);
    assert!(
        !unresolved.is_empty()
            && unresolved
                .iter()
                .all(|item| item["reason"] == "stylesheet needs a build"),
        "{node}"
    );
}

pub(super) fn check(c: &Case) -> Result {
    let project = c.dir.path().join("tsx");
    fs::create_dir(&project)?;
    let mut files = Extractor::new(c, &project);
    modules_and_tokens(&mut files)?;
    sizes(&mut files)?;
    for table in TABLES {
        table.check(&mut files)?;
    }
    gaps(&mut files)?;
    cascade(&mut files)?;
    spacing(&mut files)?;
    flex(&mut files)?;
    files.models.validate()
}

fn modules_and_tokens(files: &mut Extractor) -> Result {
    files.write(
        "App.tsx",
        "import { View as Aliased } from \"./View\";\nexport default function App() { return <Aliased />; }",
    )?;
    files.write(
        VIEW,
        "import \"./App\";\nexport const View = () => <p className=\"p-6\">안녕🌿</p>;",
    )?;
    let model = files.extract("App.tsx")?;
    assert_eq!(array(&model["files"]).len(), 2);
    assert_eq!(model["screens"][0]["component"], "App.tsx#App");
    let components = &model["components"];
    assert_eq!(components[0]["root"]["component"], "View.tsx#View");
    let view = &components[1]["root"];
    assert!(view.get("style").is_none());
    assert_eq!(view["unresolvedStyle"][0]["text"], "p-6");
    // Offsets count bytes, not UTF-16 units.
    assert_eq!(
        source(&files.project.join(VIEW), &view["children"][0]["location"])?,
        "안녕🌿"
    );

    files.write(
        VIEW,
        "import \"./theme.css\"; export const View = () => <p className=\"text-brand bg-loop rounded-card px-card gap-4\">Preview</p>;",
    )?;
    files.write("theme.css", include_str!("theme.css").trim_end())?;
    let model = files.extract(VIEW)?;
    let token = |name: &str| find(&model["tokens"], "name", name);
    assert_eq!(
        token("--color-brand")["value"],
        json!({"kind":"token","token":"theme.css#--color-primary",
            "resolved":{"kind":"color","value":"#aabbcc"}})
    );
    let spacing = token("--spacing-card");
    assert_eq!(spacing["group"], "spacing");
    assert_eq!(spacing["location"]["file"], "theme.css");
    assert_same(
        &spacing["value"],
        &json!({"kind":"token","token":"theme.css#--spacing-edge","resolved":length(0.75, "rem")}),
    );
    assert_eq!(token("--color-loop")["value"]["text"], "var(--color-cycle)");
    let root = &model["components"][0]["root"];
    assert!(root.get("style").is_none());
    assert!(array(&root["unresolvedStyle"]).len() >= 5);

    files.write(
        "theme.css",
        "@import \"uninstalled-css-framework\"; @theme { --color-brand: #1d4ed8; }",
    )?;
    let model = files.extract(VIEW)?;
    let root = &model["components"][0]["root"];
    assert!(root.get("style").is_none());
    needs_build(root);
    Ok(())
}

fn children(model: &Value) -> &[Value] {
    array(&model["components"][0]["root"]["children"])
}

fn sizes(files: &mut Extractor) -> Result {
    files.write(
        SHEET,
        ".box {width: auto; height: 0; min-width: 24px; max-width: 75%; min-height: 1em; max-height: 12rem;}",
    )?;
    files.write(
        "Sizes.tsx",
        r#"import sheet from "./View.module.css"; export function Sizes(){return <main><p className={sheet.box}/><p style={{width:"auto",height:0,minWidth:24,maxWidth:"75%",minHeight:"1em",maxHeight:"12rem"}}/></main>}"#,
    )?;
    let model = files.extract("Sizes.tsx")?;
    let expected = json!([
        ["width", keyword("auto")],
        ["height", length(0, "px")],
        ["minWidth", length(24, "px")],
        ["maxWidth", length(75, "percent")],
        ["minHeight", length(1, "em")],
        ["maxHeight", length(12, "rem")],
    ]);
    for (child, file) in children(&model).iter().zip([SHEET, "Sizes.tsx"]) {
        assert_same(&declarations(child), &expected);
        for declaration in array(&child["style"]) {
            files.located(declaration, file)?;
        }
    }
    assert_eq!(children(&model).len(), 2);

    // Viewport lengths stay unresolved with a typed refinement.
    files.write(
        SHEET,
        ".box {width: 20vw; max-width: clamp(60px, 12vw, 150px);}",
    )?;
    files.write(
        "ViewportSizes.tsx",
        r#"import sheet from "./View.module.css"; export function ViewportSizes(){return <main><p className={sheet.box}/><p style={{width:"20vw",maxWidth:"clamp(60px, 12vw, 150px)"}}/></main>}"#,
    )?;
    let model = files.extract("ViewportSizes.tsx")?;
    for child in children(&model) {
        for (property, refinement) in [
            ("width", length(20, "vw")),
            (
                "maxWidth",
                json!({"kind":"clamp","min":{"value":60,"unit":"px"},
                    "preferred":{"value":12,"unit":"vw"},"max":{"value":150,"unit":"px"}}),
            ),
        ] {
            let value = value(child, property);
            assert_eq!(value["kind"], "unresolved", "{property}");
            assert_same(&value["refinement"], &refinement);
        }
    }
    Ok(())
}

/// One property written in a CSS module and inline. `$` stands for the value.
struct Table {
    entry: &'static str,
    property: &'static str,
    css: &'static str,
    tsx: &'static str,
    rows: &'static [Row],
}
/// CSS text, TSX expression and the value. Without one, both stay unresolved with their text.
type Row = (&'static str, &'static str, Expected);
#[derive(Clone, Copy)]
enum Expected {
    Number(f64),
    Length(f64, &'static str),
    Unresolved,
}
use Expected::{Length, Number, Unresolved};

const TABLES: [Table; 4] = [
    Table {
        entry: "Grow.tsx",
        property: "grow",
        css: ".panel { flex-grow: $; }",
        tsx: r#"import sheet from "./View.module.css"; export function Grow({ratio}) { return <main><p className={sheet.panel}/><p style={{flexGrow:$}}/></main>; }"#,
        rows: &[
            ("0", "0", Number(0.0)),
            ("2.5", "2.5", Number(2.5)),
            (".5", "\"0.5\"", Number(0.5)),
            ("-1", "-1", Unresolved),
            ("12px", "\"12px\"", Unresolved),
            ("var(--ratio)", "ratio", Unresolved),
        ],
    },
    Table {
        entry: "Tracking.tsx",
        property: "letterSpacing",
        css: ".label { letter-spacing: $; }",
        tsx: r#"import s from "./View.module.css"; export function Tracking({tracking}){return <main><p className={s.label}/><p style={{letterSpacing:$}}/></main>}"#,
        rows: &[
            ("-0.75px", "-0.75", Length(-0.75, "px")),
            ("0", "0", Length(0.0, "px")),
            ("0.08em", "\"0.08em\"", Length(0.08, "em")),
            ("normal", "\"normal\"", Unresolved),
            ("var(--tracking)", "tracking", Unresolved),
        ],
    },
    Table {
        entry: "Leading.tsx",
        property: "lineHeight",
        css: ".sample {line-height: $;}",
        tsx: r#"import s from "./View.module.css"; export function Leading(props){return <div><p className={s.sample}/><p style={{lineHeight:$}}/></div>}"#,
        rows: &[
            ("1.5", "1.5", Number(1.5)),
            ("24px", "\"24px\"", Length(24.0, "px")),
            ("120%", "\"120%\"", Length(120.0, "percent")),
            ("0", "0", Number(0.0)),
            ("normal", "\"normal\"", Unresolved),
            ("-1", "-1", Unresolved),
            ("var(--leading)", "props.leading", Unresolved),
        ],
    },
    Table {
        entry: "Border.tsx",
        property: "borderWidth",
        css: ".panel { border-width: $; }",
        tsx: r#"import s from "./View.module.css"; export function Border({edge}){return <main><p className={s.panel}/><p style={{borderWidth:$}}/></main>}"#,
        rows: &[
            ("2px", "2", Length(2.0, "px")),
            ("0", "0", Length(0.0, "px")),
            (
                "0.2em 0.2em 0.2em 0.2em",
                "\"0.2em 0.2em 0.2em 0.2em\"",
                Length(0.2, "em"),
            ),
            ("1px 2px", "\"1px 2px\"", Unresolved),
            ("10%", "\"10%\"", Unresolved),
            ("-2px", "-2", Unresolved),
            ("var(--edge)", "edge", Unresolved),
        ],
    },
];

impl Table {
    fn check(&self, files: &mut Extractor) -> Result {
        for (css, tsx, expected) in self.rows {
            files.write(SHEET, &self.css.replacen('$', css, 1))?;
            files.write(self.entry, &self.tsx.replacen('$', tsx, 1))?;
            let model = files.extract(self.entry)?;
            let [sheet, inline] = children(&model) else {
                return Err(format!("{}: expected two elements", self.entry).into());
            };
            for (child, file, text) in [(sheet, SHEET, css), (inline, self.entry, tsx)] {
                let declaration = &child["style"][0];
                assert_eq!(declaration["property"], self.property, "{text}");
                let value = &declaration["value"];
                match *expected {
                    Number(expected) => assert_same(value, &number(expected)),
                    Length(expected, unit) => assert_same(value, &length(expected, unit)),
                    Unresolved => {
                        assert_eq!(value["kind"], "unresolved", "{text}");
                        assert_eq!(value["text"], *text);
                    }
                }
                files.located(declaration, file)?;
            }
        }
        Ok(())
    }
}

fn gaps(files: &mut Extractor) -> Result {
    files.write(
        SHEET,
        ".card {gap: 1.5rem 1.5rem;} .other {gap: 2px 5%; row-gap: 3px;}",
    )?;
    files.write(
        "Gaps.tsx",
        r#"import s from "./View.module.css"; export function Gaps(){return <div><p className={s.card}/><p style={{gap:"1.5rem 1.5rem"}}/><p className={s.other}/><p style={{gap:"2px 5%",columnGap:3}}/></div>}"#,
    )?;
    let model = files.extract("Gaps.tsx")?;
    let [css, inline, mixed_css, mixed_inline] = children(&model) else {
        return Err("expected four gap elements".into());
    };
    for child in [css, inline] {
        assert_eq!(child["style"][0]["property"], "gap");
        assert_same(&child["style"][0]["value"], &length(1.5, "rem"));
    }
    assert_eq!(mixed_css["style"][0]["value"]["kind"], "unresolved");
    assert_eq!(mixed_css["unresolvedStyle"][0]["text"], "row-gap: 3px;");
    assert!(mixed_inline.get("style").is_none());
    assert_eq!(array(&mixed_inline["unresolvedStyle"]).len(), 2);
    Ok(())
}

/// Order, conditions and unsupported selectors of one class.
fn cascade(files: &mut Extractor) -> Result {
    files.write(
        VIEW,
        "import sheet from \"./View.module.css\";\nexport function Shadow({sheet}: {sheet: {card: string}}){return <p className={sheet.card}/>;}\nexport default function View(){return <p style={{color:\"#ffffff\"}} className={sheet.card}/>;}",
    )?;
    files.write(
        SHEET,
        "p.card { color: #321; }\n.card { color: #abc; }\n@media (min-width: 40rem) { .card { gap: 12px; } }\n.card { width: var(--runtime-width); }\naside.card { height: 40px; }",
    )?;
    let model = files.extract(VIEW)?;
    let [shadow, card] = array(&model["components"]) else {
        return Err("expected two components".into());
    };
    let (shadow, card) = (&shadow["root"], &card["root"]);
    let has_class =
        |node: &Value| string(&node["unresolvedStyle"][0]["text"]).contains("sheet.card");
    // The parameter hides the imported stylesheet.
    assert!(shadow.get("style").is_none());
    assert!(has_class(shadow), "{shadow}");
    let style = array(&card["style"]);
    let values: Vec<_> = style
        .iter()
        .map(|item| json!([item["property"], item["value"].get("value")]))
        .collect();
    assert_same(
        &json!(values),
        &json!([
            ["color", "#aabbcc"],
            ["gap", 12],
            ["width", null],
            ["color", "#332211"],
            ["color", "#ffffff"],
        ]),
    );
    assert_same(
        &style[1]["when"],
        &json!({"minWidth":{"value":40,"unit":"rem"}}),
    );
    assert_eq!(style[2]["value"]["kind"], "unresolved");
    let from = &style[1]["from"];
    assert_eq!(from["syntax"], "stylesheet");
    assert_eq!(from["location"]["file"], SHEET);
    assert_eq!(
        source(&files.project.join(SHEET), &from["location"])?,
        "gap: 12px;"
    );
    for unsupported in [
        ".wrapper .card {color:blue}",
        ".card {color:red!important}",
        "@media print {.card {color:blue}}",
    ] {
        files.write(SHEET, &format!(".card {{padding:2px;}} {unsupported}"))?;
        let model = files.extract(VIEW)?;
        let root = &model["components"][1]["root"];
        assert!(has_class(root), "{unsupported}: {root}");
        assert_eq!(array(&root["style"]).len(), 1, "{unsupported}");
    }
    Ok(())
}

fn spacing(files: &mut Extractor) -> Result {
    files.write(
        SHEET,
        ".card {padding-inline-start: 12px; padding-bottom: 1rem; margin-inline-end: auto; margin-top: -4px;}",
    )?;
    files.write(
        VIEW,
        "import sheet from \"./View.module.css\";\nexport default function View(){return <section><p className={sheet.card}/><p style={{paddingInlineStart:12, paddingBottom:\"1rem\", marginInlineEnd:\"auto\", marginTop:-4}}/></section>;}",
    )?;
    let model = files.extract(VIEW)?;
    assert_eq!(children(&model).len(), 2);
    for (child, syntax) in children(&model).iter().zip(["stylesheet", "inline"]) {
        assert_same(
            &declarations(child),
            &json!([
                ["paddingStart", length(12, "px")],
                ["paddingBottom", length(1, "rem")],
                ["marginEnd", keyword("auto")],
                ["marginTop", length(-4, "px")],
            ]),
        );
        for declaration in array(&child["style"]) {
            assert_eq!(declaration["from"]["syntax"], syntax);
        }
    }

    files.write(
        SHEET,
        ".card {margin: 1rem auto -4px; padding-inline: 2px 5%; margin-inline: auto -3px;}",
    )?;
    files.write(
        VIEW,
        r#"import s from "./View.module.css"; export function View(){return <div><p className={s.card}/><p style={{margin:"1rem auto -4px",paddingInline:"2px 5%",marginInline:"auto -3px"}}/></div>}"#,
    )?;
    let model = files.extract(VIEW)?;
    for child in children(&model) {
        let values: Vec<_> = array(&child["style"])
            .iter()
            .map(|item| json!([item["property"], item["value"]["value"]]))
            .collect();
        assert_same(
            &json!(values),
            &json!([
                ["marginTop", 1],
                ["marginEnd", "auto"],
                ["marginBottom", -4],
                ["marginStart", "auto"],
                ["paddingStart", 2],
                ["paddingEnd", 5],
                ["marginStart", "auto"],
                ["marginEnd", -3],
            ]),
        );
    }
    Ok(())
}

fn flex(files: &mut Extractor) -> Result {
    files.write(
        SHEET,
        ".panel {flex-direction: column; align-items: flex-end; justify-content: space-evenly; flex-wrap: wrap;} .reverse {flex-direction: column-reverse;} .unknown {align-items: safe center; flex-direction: diagonal;} .stretch {justify-content: stretch;}",
    )?;
    files.write(
        "Flex.tsx",
        r#"import s from "./View.module.css"; export function Flex({center}){return <main><p className={s.panel}/><p style={{flexDirection:"column",alignItems:"flex-end",justifyContent:"space-evenly",flexWrap:"wrap"}}/><p className={s.reverse}/><p style={{flexDirection:"row-reverse"}}/><p className={s.unknown}/><p style={{alignItems:center,justifyContent:"diagonal"}}/><p className={s.stretch}/><p style={{justifyContent:"stretch"}}/></main>}"#,
    )?;
    let model = files.extract("Flex.tsx")?;
    let panel = json!([
        ["direction", keyword("column")],
        ["alignItems", keyword("end")],
        ["justifyContent", keyword("spaceEvenly")],
        ["wrap", keyword("wrap")],
    ]);
    let direction = |value: &str| Some(json!([["direction", keyword(value)]]));
    let stretch = Some(json!([["justifyContent", keyword("stretch")]]));
    let expected = [
        (Some(panel.clone()), "stylesheet"),
        (Some(panel), "inline"),
        (direction("column-reverse"), "stylesheet"),
        (direction("row-reverse"), "inline"),
        (None, "stylesheet"),
        (None, "inline"),
        (stretch.clone(), "stylesheet"),
        (stretch, "inline"),
    ];
    let elements = children(&model);
    assert_eq!(elements.len(), expected.len());
    for (node, (expected, syntax)) in elements.iter().zip(&expected) {
        let Some(expected) = expected else { continue };
        assert_same(&declarations(node), expected);
        let file = if *syntax == "inline" {
            "Flex.tsx"
        } else {
            SHEET
        };
        for declaration in array(&node["style"]) {
            assert_eq!(declaration["from"]["syntax"], *syntax);
            files.located(declaration, file)?;
        }
    }
    for (node, texts) in [
        (&elements[4], ["safe center", "diagonal"]),
        (&elements[5], ["center", "\"diagonal\""]),
    ] {
        let found: Vec<_> = array(&node["style"])
            .iter()
            .map(|item| [&item["value"]["kind"], &item["value"]["text"]].map(string))
            .collect();
        assert_eq!(found, texts.map(|text| ["unresolved", text]));
    }
    Ok(())
}
