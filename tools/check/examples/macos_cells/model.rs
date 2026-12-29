//! The recorded schema-v1 fixture shape, including source locations and field order.
use serde::Serialize;
use serde_json::Number;

pub const INK: &str = "#123456";
pub const BLUE: &str = "#2563eb";
pub const RED: &str = "#ff0000";
pub const WHITE: &str = "#ffffff";
pub const GRAY: &str = "#e5e7eb";
const FILE: &str = "src/App.tsx";

#[derive(Serialize)]
struct Location {
    file: &'static str,
    line: u8,
    column: u8,
    start: u8,
    end: u8,
}
fn loc() -> Location {
    Location {
        file: FILE,
        line: 1,
        column: 1,
        start: 0,
        end: 1,
    }
}
#[derive(Serialize)]
struct FromStyle {
    syntax: &'static str,
    text: String,
    location: Location,
}
#[derive(Serialize)]
pub struct Decl {
    property: String,
    value: Value,
    from: FromStyle,
}
#[derive(Serialize)]
pub struct Length {
    value: Number,
    unit: &'static str,
}
impl Length {
    pub fn px(n: u32) -> Self {
        Self {
            value: n.into(),
            unit: "px",
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Value {
    Keyword {
        value: &'static str,
    },
    Color {
        value: &'static str,
    },
    Length(Length),
    Clamp {
        min: Length,
        preferred: Length,
        max: Length,
    },
    Tracks {
        tracks: [Length; 1],
    },
    Unresolved {
        text: String,
        reason: &'static str,
    },
}
#[derive(Serialize)]
pub struct Element {
    kind: &'static str,
    id: String,
    tag: &'static str,
    location: Location,
    role: &'static str,
    style: Vec<Decl>,
    children: Vec<Element>,
}

pub fn decl(property: &str, value: Value) -> Decl {
    Decl {
        property: property.into(),
        value,
        from: FromStyle {
            syntax: "inline",
            text: format!("{property}: fixture"),
            location: loc(),
        },
    }
}
pub fn keyword(property: &str, value: &'static str) -> Decl {
    decl(property, Value::Keyword { value })
}
pub fn color(property: &str, value: &'static str) -> Decl {
    decl(property, Value::Color { value })
}
pub fn px(property: &str, n: u32) -> Decl {
    decl(property, Value::Length(Length::px(n)))
}
pub fn length(unit: &'static str, value: Number) -> Value {
    Value::Length(Length { value, unit })
}
pub fn rect(w: u32, h: u32, rgb: &'static str) -> Vec<Decl> {
    vec![px("width", w), px("height", h), color("background", rgb)]
}
pub fn margins() -> [Decl; 2] {
    [px("marginStart", 20), px("marginTop", 20)]
}
pub fn padding() -> [Decl; 2] {
    [px("paddingStart", 20), px("paddingTop", 20)]
}
pub fn element(id: &str, style: Vec<Decl>, children: Vec<Element>) -> Element {
    Element {
        kind: "element",
        id: format!("node:{id}"),
        tag: "div",
        location: loc(),
        role: "container",
        style,
        children,
    }
}
pub fn root(flex: bool, extra: Vec<Decl>, children: Vec<Element>) -> Element {
    let mut style = vec![];
    if flex {
        style.extend([keyword("display", "flex"), keyword("direction", "column")]);
    }
    style.extend([keyword("width", "fill"), keyword("height", "fill")]);
    style.extend(extra);
    element("root", style, children)
}

#[derive(Serialize)]
struct Extractor {
    name: &'static str,
    version: &'static str,
}
#[derive(Serialize)]
struct File {
    path: &'static str,
    language: &'static str,
    sha256: String,
}
#[derive(Serialize)]
struct Component {
    id: &'static str,
    name: &'static str,
    location: Location,
    root: Element,
}
#[derive(Serialize)]
struct Screen {
    id: &'static str,
    name: &'static str,
    component: &'static str,
    origin: &'static str,
    location: Location,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Model {
    schema_version: u8,
    extractor: Extractor,
    files: [File; 1],
    components: [Component; 1],
    screens: [Screen; 1],
    item_schemas: [(); 0],
    tokens: [(); 0],
    edges: [(); 0],
    diagnostics: [(); 0],
    motion: [(); 0],
}
pub fn model(root: Element) -> impl Serialize {
    Model {
        schema_version: 1,
        extractor: Extractor {
            name: "dui-render-macos-cell-fixture",
            version: "0.1.0",
        },
        files: [File {
            path: FILE,
            language: "typescript",
            sha256: "0".repeat(64),
        }],
        components: [Component {
            id: "component:App",
            name: "App",
            location: loc(),
            root,
        }],
        screens: [Screen {
            id: "screen:app",
            name: "App",
            component: "component:App",
            origin: "syntax",
            location: loc(),
        }],
        item_schemas: [],
        tokens: [],
        edges: [],
        diagnostics: [],
        motion: [],
    }
}

#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct Sample {
    x: i32,
    y: i32,
    rgb: &'static str,
    tolerance: u8,
}
pub fn sample(x: impl Into<f64>, y: impl Into<f64>, rgb: &'static str) -> Sample {
    let scale = |v: f64| (2. * v + 0.5).floor() as i32;
    Sample {
        x: scale(x.into()),
        y: scale(y.into()),
        rgb,
        tolerance: 2,
    }
}
