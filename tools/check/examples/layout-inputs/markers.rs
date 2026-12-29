//! One case table supplies both the reference HTML and expanded source model.
use super::{Path, Result, Serialize, fs, pretty};
use sha2::{Digest, Sha256};
use std::fmt::Write;

type Text = &'static str;
const HTML: Text = "crates/dui-layout/tests/fixtures/list-markers/list-markers.html";
const WIDTH: u32 = 320;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    id: Text,
    list_tag: Text,
    position: Text,
    list_style_type: Text,
    marker_font_size: u32,
    item_font_size: u32,
    item_text: Text,
    #[serde(skip_serializing_if = "Option::is_none")]
    counter_text: Option<Text>,
    #[serde(skip_serializing_if = "Option::is_none")]
    counter_style: Option<Text>,
}
fn cases() -> Vec<Case> {
    [
        ("ul-outside-disc", "ul", "outside", "disc", 16, Some("• ")),
        ("ul-inside-disc", "ul", "inside", "disc", 16, Some("• ")),
        (
            "ul-outside-square",
            "ul",
            "outside",
            "square",
            16,
            Some("▪ "),
        ),
        ("ul-inside-square", "ul", "inside", "square", 16, Some("▪ ")),
        (
            "ol-outside-decimal",
            "ol",
            "outside",
            "decimal",
            16,
            Some("1. "),
        ),
        (
            "ol-inside-decimal",
            "ol",
            "inside",
            "decimal",
            16,
            Some("1. "),
        ),
        (
            "ol-outside-lower-alpha",
            "ol",
            "outside",
            "lower-alpha",
            16,
            Some("a. "),
        ),
        (
            "ol-inside-lower-alpha",
            "ol",
            "inside",
            "lower-alpha",
            16,
            Some("a. "),
        ),
        ("large-marker", "ol", "outside", "decimal", 32, Some("1. ")),
        ("none", "ul", "outside", "none", 16, None),
    ]
    .into_iter()
    .map(
        |(id, list_tag, position, list_style_type, marker_font_size, counter_text)| Case {
            id,
            list_tag,
            position,
            list_style_type,
            marker_font_size,
            item_font_size: 16,
            item_text: "alpha",
            counter_text,
            counter_style: counter_text.map(|_| list_style_type),
        },
    )
    .collect()
}
fn html(cases: &[Case]) -> Result<String> {
    let mut css = String::new();
    let mut rows = String::new();
    for case in cases {
        if case.marker_font_size != case.item_font_size {
            write!(
                css,
                "#{}::marker{{font-size:{}px}}",
                case.id, case.marker_font_size
            )?;
        }
        writeln!(
            rows,
            r#"<div class="case"><{tag}><li id="{}" style="list-style-position:{};list-style-type:{}">{}<span class="probe"></span></li></{tag}></div>"#,
            case.id,
            case.position,
            case.list_style_type,
            case.item_text,
            tag = case.list_tag
        )?;
    }
    Ok(format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>List marker layout fixture</title>
<style>html,body{{margin:0;padding:0}}body{{font-family:Arial;font-size:16px;line-height:normal}}.case{{width:{WIDTH}px}}ul,ol{{margin:0;padding-inline-start:48px}}li{{margin:0;padding:0;border:0}}.probe{{display:inline-block;width:0;height:1px;margin:0;padding:0;border:0}}{css}</style>
</head>
<body>
{rows}</body>
</html>
"#
    ))
}
#[derive(Serialize)]
struct Location {
    file: Text,
    line: u8,
    column: u8,
    start: u8,
    end: u8,
}
const LOCATION: Location = Location {
    file: HTML,
    line: 1,
    column: 1,
    start: 0,
    end: 1,
};
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Value {
    Keyword { value: Text },
    Number { value: u32 },
    Length { value: u32, unit: Text },
}
fn px(value: u32) -> Value {
    Value::Length { value, unit: "px" }
}
fn keyword(value: Text) -> Value {
    Value::Keyword { value }
}
#[derive(Serialize)]
struct Origin {
    syntax: Text,
    text: String,
    location: Location,
}
#[derive(Serialize)]
struct Declaration {
    property: Text,
    value: Value,
    from: Origin,
}
fn declaration(property: Text, value: Value) -> Declaration {
    Declaration {
        property,
        value,
        from: Origin {
            syntax: "inline",
            text: format!("{property}: fixture"),
            location: LOCATION,
        },
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Font {
    kind: Text,
    family: Value,
    size: Value,
    weight: Value,
    style: Value,
    letter_spacing: Value,
    line_height: Value,
    white_space: Value,
    text_transform: Value,
    variant_numeric: Value,
}
#[derive(Serialize)]
struct Position {
    kind: Text,
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Content {
    Text {
        text: Text,
        #[serde(rename = "counterStyle")]
        counter_style: Text,
    },
    None,
}
#[derive(Serialize)]
struct Marker {
    position: Position,
    content: Content,
    font: Font,
    location: Location,
}
impl Case {
    fn marker(&self) -> Marker {
        Marker {
            position: Position {
                kind: self.position,
            },
            content: match self.counter_text {
                Some(text) => Content::Text {
                    text,
                    counter_style: self.list_style_type,
                },
                None => Content::None,
            },
            font: Font {
                kind: "resolved",
                family: keyword("Arial"),
                size: px(self.marker_font_size),
                weight: Value::Number { value: 400 },
                style: keyword("normal"),
                letter_spacing: keyword("normal"),
                line_height: keyword("normal"),
                white_space: keyword("pre"),
                text_transform: keyword("none"),
                variant_numeric: keyword("tabular-nums"),
            },
            location: LOCATION,
        }
    }
    fn node(&self) -> Element {
        let text = TextNode {
            kind: "text",
            id: format!("{}/text", self.id),
            parts: [Literal {
                kind: "literal",
                value: self.item_text,
            }],
            location: LOCATION,
        };
        let mut item = element(
            self.id.into(),
            "li",
            vec![Node::Text(text)],
            vec![
                declaration("display", keyword("list-item")),
                declaration("fontFamily", keyword("Arial")),
                declaration("fontSize", px(self.item_font_size)),
                declaration("listStyleType", keyword(self.list_style_type)),
                declaration("listStylePosition", keyword(self.position)),
            ],
        );
        item.marker = Some(Box::new(self.marker()));
        let list = element(
            format!("{}-list", self.id),
            self.list_tag,
            vec![Node::Element(item)],
            vec![
                declaration("marginTop", px(0)),
                declaration("marginBottom", px(0)),
                declaration("paddingStart", px(48)),
            ],
        );
        container(format!("{}-case", self.id), vec![Node::Element(list)])
    }
}
#[derive(Serialize)]
struct Literal {
    kind: Text,
    value: Text,
}
#[derive(Serialize)]
struct TextNode {
    kind: Text,
    id: String,
    parts: [Literal; 1],
    location: Location,
}
#[derive(Serialize)]
struct Element {
    kind: Text,
    id: String,
    tag: Text,
    location: Location,
    style: Vec<Declaration>,
    #[serde(skip_serializing_if = "Option::is_none")]
    marker: Option<Box<Marker>>,
    children: Vec<Node>,
}
#[derive(Serialize)]
#[serde(untagged)]
enum Node {
    Element(Element),
    Text(TextNode),
}
fn element(id: String, tag: Text, children: Vec<Node>, style: Vec<Declaration>) -> Element {
    Element {
        kind: "element",
        id,
        tag,
        location: LOCATION,
        style,
        marker: None,
        children,
    }
}
fn container(id: String, children: Vec<Node>) -> Element {
    element(id, "div", children, vec![declaration("width", px(WIDTH))])
}

#[derive(Serialize)]
struct Extractor {
    name: Text,
    version: Text,
}
#[derive(Serialize)]
struct File {
    path: Text,
    language: Text,
    sha256: String,
}
#[derive(Serialize)]
struct Component {
    id: Text,
    name: Text,
    location: Location,
    root: Element,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Model {
    schema_version: u8,
    extractor: Extractor,
    files: [File; 1],
    components: [Component; 1],
}
#[derive(Serialize)]
struct Viewport {
    width: u32,
    height: u32,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fixtures {
    schema_version: u8,
    generated_by: Text,
    viewport: Viewport,
    font_family: Text,
    cases: Vec<Case>,
}

pub(super) fn generate(dir: &Path, check: bool) -> Result {
    let cases = cases();
    let html = html(&cases)?;
    let model = Model {
        schema_version: 1,
        extractor: Extractor {
            name: "dui-list-marker-fixture-generator",
            version: "1",
        },
        files: [File {
            path: HTML,
            language: "html",
            sha256: format!("{:x}", Sha256::digest(&html)),
        }],
        components: [Component {
            id: "list-marker-fixture",
            name: "ListMarkerFixture",
            location: LOCATION,
            root: container(
                "fixture-root".into(),
                cases.iter().map(|c| Node::Element(c.node())).collect(),
            ),
        }],
    };
    let fixtures = Fixtures {
        schema_version: 1,
        generated_by: "tools/check/examples/layout-inputs/markers.rs",
        viewport: Viewport {
            width: WIDTH,
            height: 500,
        },
        font_family: "Arial",
        cases,
    };
    if !check {
        fs::create_dir_all(dir)?;
    }
    for (name, contents) in [
        ("list-markers.html", html),
        ("expanded-model.json", pretty(&model)?),
        ("cases.json", pretty(&fixtures)?),
    ] {
        let path = dir.join(name);
        if check {
            if fs::read_to_string(&path)? != contents {
                return Err(format!("{} is stale", path.display()).into());
            }
        } else {
            fs::write(path, contents)?;
        }
    }
    println!(
        "{}",
        serde_json::json!({"fixture":dir.canonicalize()?,"cases":fixtures.cases.len()})
    );
    Ok(())
}
#[test]
fn checked_in_inputs_are_fresh() -> Result {
    generate(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(Path::new(HTML).parent().expect("fixture directory")),
        true,
    )
}
