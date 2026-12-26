// A probe is one authored Item assignment. Remove it before emitting either input.
use serde_json::{Value, json};

const BLUE: &str = "#1964bd";
const INK: &str = "#173855";
const TEAL: &str = "#008478";
const GOLD: &str = "#ffb44a";
const CORAL: &str = "#e45d46";
mod layers;
const COUNT: usize = 20;

#[derive(Default)]
struct Item {
    color: &'static str,
    properties: Vec<(&'static str, Value)>,
    children: Vec<Item>,
}

impl Item {
    fn new(color: &'static str) -> Self {
        Self {
            color,
            ..Self::default()
        }
    }
    fn set(mut self, name: &'static str, value: impl Into<Value>) -> Self {
        self.properties.push((name, value.into()));
        self
    }
    fn at(self, x: i32, y: i32) -> Self {
        self.set("x", x).set("y", y)
    }
    fn size(self, w: i32, h: i32) -> Self {
        self.set("width", w).set("height", h)
    }
    fn child(mut self, child: Item) -> Self {
        self.children.push(child);
        self
    }
}

struct Probe {
    input: &'static str,
    value: Value,
    target: Item,
    ancestor: Option<(&'static str, Value)>,
    behind: Option<Item>,
    above: Option<Item>,
}

impl Probe {
    fn new(input: &'static str, value: impl Into<Value>, target: Item) -> Self {
        Self {
            input,
            value: value.into(),
            target,
            ancestor: None,
            behind: None,
            above: None,
        }
    }

    fn panel(self, omit: bool) -> Item {
        let mut panel = Item::new("#e4eef7");
        panel.properties.extend(self.ancestor);
        panel.children.extend(self.behind);
        panel.children.push(if omit {
            self.target
        } else {
            self.target.set(self.input, self.value)
        });
        panel.children.extend(self.above);
        panel
    }
}

fn panels(w: i32, h: i32) -> [Probe; COUNT] {
    let fill = || Item::new(BLUE).set("anchors.fill", "parent");
    let edge = |name, amount| Probe::new(name, amount, fill().set("anchors.margins", 6));
    let bar = || Item::new(TEAL).at(w / 4, h / 4);
    let overlap = || {
        Item::new(INK)
            .at(16, 8)
            .size(w - 64, h - 24)
            .child(Item::new(GOLD).at(24, 12).size(w - 64, h - 24))
    };
    [
        Probe::new("anchors.fill", "parent", Item::new(TEAL).size(36, 24)),
        Probe::new("anchors.margins", 12, fill()),
        edge("anchors.leftMargin", 32),
        edge("anchors.rightMargin", 34),
        edge("anchors.topMargin", 18),
        edge("anchors.bottomMargin", 20),
        Probe::new(
            "x",
            w / 2,
            Item::new(CORAL).set("y", 10).size(w / 3, h - 20),
        ),
        Probe::new("y", h / 2, Item::new(INK).set("x", 16).size(w - 32, h / 3)),
        Probe::new(
            "width",
            w / 2,
            bar().set("implicitWidth", 18).set("height", h / 2),
        ),
        Probe::new(
            "height",
            h / 2,
            bar().set("implicitHeight", 8).set("width", w / 2),
        ),
        Probe::new("implicitWidth", w / 2, bar().set("height", h / 2)),
        Probe::new("implicitHeight", h / 2, bar().set("width", w / 2)),
        Probe::new("clip", true, overlap()),
        Probe::new("opacity", 0.5, bar().size(w / 2, h / 2)),
        Probe::new(
            "rotation",
            90,
            Item::new(CORAL).at(w / 2 - 24, h / 2 - 10).size(48, 20),
        ),
        Probe::new("scale", 0.5, bar().size(48, 32)),
        Probe::new(
            "transformOrigin",
            "TopLeft",
            bar().size(64, 36).set("scale", 0.5),
        ),
        Probe {
            behind: Some(Item::new(GOLD).at(12, 8).size(w - 24, h - 16)),
            ..Probe::new("visible", false, bar().size(w / 2, h / 2))
        },
        Probe {
            above: Some(Item::new(CORAL).at(w / 3, 16).size(w / 2, h - 24)),
            ..Probe::new("z", 3, Item::new(INK).at(16, 8).size(w / 2, h - 24))
        },
        Probe::new("layer.enabled", true, overlap().set("opacity", 0.5)),
    ]
}
#[derive(Clone, Copy)]
pub struct Screen {
    pub width: i32,
    pub height: i32,
    pub columns: i32,
    pub layers: bool,
}
const SMALL: Screen = Screen {
    width: 390,
    height: 844,
    columns: 2,
    layers: false,
};
const LARGE: Screen = Screen {
    width: 1440,
    height: 920,
    columns: 4,
    layers: false,
};
pub const SCREENS: [Screen; 4] = [
    SMALL,
    LARGE,
    Screen {
        layers: true,
        ..SMALL
    },
    Screen {
        layers: true,
        ..LARGE
    },
];

impl Screen {
    pub fn tile(self, index: i32) -> [i32; 4] {
        let width = self.width / self.columns;
        let count = if self.layers { layers::COUNT } else { COUNT };
        let height = self.height / (count as i32 / self.columns);
        [
            width * (index % self.columns) + 6,
            height * (index / self.columns) + 6,
            width - 12,
            height - 12,
        ]
    }
    pub fn name(self, omit: bool) -> String {
        format!(
            "{}{}x{}-{}",
            if self.layers { "layers-" } else { "" },
            self.width,
            self.height,
            if omit { "omit" } else { "base" }
        )
    }
    pub fn inputs(self) -> Vec<&'static str> {
        self.probes().into_iter().map(|p| p.input).collect()
    }
    fn probes(self) -> Vec<Probe> {
        let [_, _, w, h] = self.tile(0);
        if self.layers {
            layers::panels(w, h).into()
        } else {
            panels(w, h).into()
        }
    }
    pub fn scene(self, omit: bool) -> (Source, Value) {
        let mut root = Item::new("#fafbfd").size(self.width, self.height);
        let [_, _, w, h] = self.tile(0);
        for (i, panel) in self.probes().into_iter().enumerate() {
            let [x, y, _, _] = self.tile(i as i32);
            root.children.push(panel.panel(omit).at(x, y).size(w, h));
        }
        let mut source = Source::new();
        let input = root.emit(&mut source, "root");

        source.document.push_str("\n]\n");
        (source, input)
    }
}

// Both consumers get authored literals. No measured geometry enters the model.
// QML isn't a v1 Language, so offsets name the generated JSON source document.
pub struct Source {
    pub qml: String,
    pub document: String,
    line: usize,
}

impl Source {
    fn new() -> Self {
        Self {
            qml: "import QtQuick\n".into(),
            document: "[".into(),
            line: 2,
        }
    }

    fn write(&mut self, text: &str) -> Value {
        self.document
            .push_str(if self.line == 2 { "\n" } else { ",\n" });
        let start = self.document.len();
        self.qml.push_str(text);
        self.qml.push('\n');
        self.document.push_str(&json!(text).to_string());
        let loc = json!({
            "file": "source.json", "line": self.line, "column": 1,
            "start": start, "end": self.document.len()
        });

        self.line += 1;
        loc
    }
}
impl Item {
    fn emit(&self, source: &mut Source, id: &str) -> Value {
        let loc = source.write(&format!(
            "Rectangle {{ objectName: \"{id}\"; color: \"{}\"",
            self.color
        ));
        let mut facts = vec![];
        for (name, value) in &self.properties {
            let expr = if let Some(ops) = value.as_array() {
                layers::qml_list(ops)
            } else {
                match value.as_str() {
                    Some("parent") => "parent".to_string(),
                    Some(origin) => format!("Item.{origin}"),
                    None => value.to_string(),
                }
            };
            let text = format!("{name}: {expr}");
            let location = source.write(&text);
            let mut fact = json!({
                "platform": "Qt", "path": format!("Item.{name}"), "value": value,
                "from": {"syntax":"inline", "text":text, "location":location}
            });
            if matches!(
                *name,
                "x" | "y" | "width" | "height" | "implicitWidth" | "implicitHeight"
            ) || name.starts_with("anchors.") && value.is_number()
            {
                fact["unit"] = json!("dp");
            }
            if matches!(*name, "x" | "y") {
                fact["parent"] = json!("free");
            }
            facts.push(fact);
        }
        let children: Vec<_> = self
            .children
            .iter()
            .enumerate()
            .map(|(i, item)| item.emit(source, &format!("{id}.{i}")))
            .collect();
        source.write("}");
        json!({
            "platform":"Qt", "type":"Rectangle", "id":id, "location":loc,
            "facts":facts, "children":children,
            "declares":[["background",{"kind":"color","value":self.color}]]
        })
    }
}
