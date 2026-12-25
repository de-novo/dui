//! SVG 2 §9.3 path data. Retain the verb and the relative form for
//! morph compatibility. Drawing reads the same commands with a pen.
use crate::FactValue;
use dui_core::source_model::DrawSegment;
use serde::Serialize;
use std::collections::BTreeMap;

mod pen;
pub use pen::Pen;

#[derive(Clone, Copy)]
struct Verb {
    absolute: &'static str,
    relative: &'static str,
    fields: &'static [&'static str],
}

fn verb(letter: u8) -> Option<Verb> {
    let (absolute, relative, fields): (&str, &str, &[&str]) = match letter.to_ascii_uppercase() {
        b'M' => ("moveTo", "relativeMoveTo", &["x", "y"]),
        b'L' => ("lineTo", "relativeLineTo", &["x", "y"]),
        b'H' => ("horizontalTo", "relativeHorizontalTo", &["x"]),
        b'V' => ("verticalTo", "relativeVerticalTo", &["y"]),
        b'Q' => ("quadTo", "relativeQuadTo", &["x1", "y1", "x", "y"]),
        b'T' => ("reflectiveQuadTo", "relativeReflectiveQuadTo", &["x", "y"]),
        b'C' => (
            "curveTo",
            "relativeCurveTo",
            &["x1", "y1", "x2", "y2", "x", "y"],
        ),
        b'S' => (
            "reflectiveCurveTo",
            "relativeReflectiveCurveTo",
            &["x2", "y2", "x", "y"],
        ),
        b'A' => (
            "arcTo",
            "relativeArcTo",
            &["rx", "ry", "rotation", "largeArc", "sweep", "x", "y"],
        ),
        b'Z' => ("close", "close", &[]),
        _ => return None,
    };
    Some(Verb {
        absolute,
        relative,
        fields,
    })
}

#[derive(Serialize)]
#[serde(untagged)]
enum Argument {
    Number(f64),
    Flag(bool),
}

#[derive(Serialize)]
pub struct Node {
    pub op: String,
    #[serde(flatten)]
    args: BTreeMap<String, Argument>,
}

struct Cursor<'a>(&'a str);
impl Cursor<'_> {
    fn skip(&mut self) -> Option<u8> {
        self.0 = self
            .0
            .trim_start_matches(|c: char| c == ',' || c.is_whitespace() || c == '\u{feff}');
        self.0.as_bytes().first().copied()
    }

    fn eat(&mut self, chars: &[u8]) -> bool {
        if self.0.as_bytes().first().is_some_and(|c| chars.contains(c)) {
            self.0 = &self.0[1..];
            true
        } else {
            false
        }
    }

    fn digits(&mut self) -> bool {
        let len = self.0.len();
        self.0 = self.0.trim_start_matches(|c: char| c.is_ascii_digit());
        self.0.len() != len
    }

    fn argument(&mut self, name: &str) -> Option<Argument> {
        let first = self.skip()?;
        if matches!(name, "largeArc" | "sweep") {
            return self.eat(b"01").then_some(Argument::Flag(first == b'1'));
        }
        let start = self.0;
        self.eat(b"+-");
        let whole = self.digits();
        let fraction = self.eat(b".") && self.digits();
        if !whole && !fraction {
            return None;
        }
        let before_power = self.0;
        if self.eat(b"Ee") {
            self.eat(b"+-");
            if !self.digits() {
                self.0 = before_power
            }
        }
        let number = start[..start.len() - self.0.len()].parse::<f64>().ok()?;
        number.is_finite().then_some(Argument::Number(number))
    }

    fn next(&mut self, command: &mut Option<u8>) -> Option<Node> {
        let first = self.skip()?;
        if first.is_ascii_alphabetic() {
            *command = Some(first);
            self.0 = &self.0[1..];
        }
        let letter = (*command)?;
        let v = verb(letter)?;
        let op = if letter.is_ascii_lowercase() {
            v.relative
        } else {
            v.absolute
        };
        let mut args = BTreeMap::new();
        for &name in v.fields {
            args.insert(name.to_owned(), self.argument(name)?);
        }
        *command = match letter {
            b'Z' | b'z' => None,
            b'm' => Some(b'l'),
            b'M' => Some(b'L'),
            other => Some(other),
        };
        Some(Node {
            op: op.to_owned(),
            args,
        })
    }
}

/// Keep a complete prefix even when a command ends early.
pub fn parse(text: &str) -> Result<Vec<Node>, String> {
    let mut cursor = Cursor(text);
    let mut command = None;
    let mut nodes = vec![];
    while let Some(node) = cursor.next(&mut command) {
        nodes.push(node)
    }
    if nodes.is_empty() && !text.trim().is_empty() {
        Err("the path data does not start with a command".into())
    } else {
        Ok(nodes)
    }
}

/// Object nodes may contain unrelated SDK fields, such as a rectangle
/// selecting the oval-arc overload. Only the scalar arguments are path data.
fn node(value: &FactValue) -> Option<Node> {
    let op = value.field("op")?.text()?.to_owned();
    if op == "arcTo" && value.field("rect").is_some() {
        return None;
    }
    let FactValue::Record(fields) = value else {
        return None;
    };
    let args = fields
        .iter()
        .filter_map(|(key, item)| {
            let arg = match item {
                FactValue::Bool(flag) => Argument::Flag(*flag),
                FactValue::Number(n) => Argument::Number(n.value),
                FactValue::Null
                | FactValue::Text(_)
                | FactValue::Record(_)
                | FactValue::List(_) => return None,
            };
            Some((key.clone(), arg))
        })
        .collect();
    Some(Node { op, args })
}

pub fn segments(data: &FactValue, pen: &mut Pen) -> Result<Vec<DrawSegment>, String> {
    let mut result = Vec::new();
    match data {
        FactValue::Text(text) => {
            for n in parse(text)? {
                pen.append(&n, &mut result)?
            }
        }
        FactValue::List(items) => {
            for item in items {
                let n = node(item).ok_or_else(|| "the path node is not path data".to_owned())?;
                pen.append(&n, &mut result)?
            }
        }
        FactValue::Null | FactValue::Bool(_) | FactValue::Record(_) | FactValue::Number(_) => {
            return Err("expected a path string or node list".into());
        }
    }
    Ok(result)
}

pub(super) fn append(value: &FactValue, pen: &mut Pen, out: &mut Vec<DrawSegment>) -> bool {
    node(value).is_some_and(|n| pen.append(&n, out).is_ok())
}
