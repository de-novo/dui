//! Adds the state probes to a source before the project's bundler reads it.
//!
//! Every position comes from the project's official compiler, as UTF-16 offsets into the same
//! text, so nothing is parsed again here.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{cmp::Reverse, collections::BTreeSet};

type Span = [usize; 2];

#[derive(Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Arms {
    If { yes: Span, no: Option<Span> },
    Conditional { yes: Span, no: Span },
    Logical { right: Span, and: bool },
}

#[derive(Clone, Deserialize)]
struct Shape {
    kind: String,
}

/// The parts of a compiler fact the probes need.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub file: String,
    start: usize,
    end: usize,
    kind: String,
    #[serde(default)]
    label: String,
    condition: Option<Span>,
    arms: Option<Arms>,
    init: Option<Span>,
    after: Option<usize>,
    owner_block: Option<usize>,
    statement_start: Option<usize>,
    shape: Option<Shape>,
    setter: Option<String>,
    /// The open prop of a dialog: its expression, or where to add it when it is absent.
    prop: Option<String>,
    expr: Option<Span>,
    insert_at: Option<usize>,
}

impl Fact {
    fn key(&self) -> String {
        let id = format!("{}#{}:{}:{}", self.file, self.start, self.end, self.kind);
        serde_json::Value::String(id).to_string()
    }

    /// The initial value of a state slot, and where its statement ends.
    fn slot(&self) -> Option<(Span, usize)> {
        let known = self
            .shape
            .as_ref()
            .is_none_or(|shape| shape.kind != "unknown");
        (self.kind == "slot" && known)
            .then_some(())
            .and(self.init)
            .zip(self.after.filter(|after| *after != 0))
    }
}

/// The runtime behind the probes, with and without type annotations.
#[derive(Clone, Copy)]
pub struct Helpers<'a> {
    pub typed: &'a str,
    pub plain: &'a str,
}

struct Edit {
    at: usize,
    open: bool,
    value: String,
}

#[derive(Default)]
struct Edits(Vec<Edit>);

impl Edits {
    fn insert(&mut self, at: usize, open: bool, value: String) {
        self.0.push(Edit { at, open, value });
    }

    fn wrap(&mut self, [start, end]: Span, prefix: String, suffix: String) {
        self.insert(start, true, prefix);
        self.insert(end, false, suffix);
    }

    /// Writes the edits into the text. At one position the closings stand before the openings,
    /// and the wrapper added first is the outer one. `None` if a position is past the end.
    fn apply(self, text: &[u16]) -> Option<Vec<u16>> {
        let mut edits: Vec<(usize, Edit)> = self.0.into_iter().enumerate().collect();
        edits.sort_by_key(|(order, edit)| {
            let nesting = if edit.open {
                (true, *order, Reverse(0))
            } else {
                (false, 0, Reverse(*order))
            };
            (edit.at, nesting)
        });
        let mut out = Vec::with_capacity(text.len() * 2);
        let mut last = 0;
        for (_, edit) in edits {
            out.extend_from_slice(text.get(last..edit.at)?);
            out.extend(edit.value.encode_utf16());
            last = edit.at;
        }
        out.extend_from_slice(&text[last..]);
        Some(out)
    }
}

fn slice(text: &[u16], [start, end]: Span) -> &[u16] {
    text.get(start..end).unwrap_or_default()
}

/// Whether the span is the only argument of the call the fact names. Source that changed after
/// the compiler read it fails here.
fn is_sole_argument(text: &[u16], fact: &Fact, init: Span) -> bool {
    let before = String::from_utf16_lossy(slice(text, [fact.start, init[0]]));
    let after = String::from_utf16_lossy(slice(text, [init[1], fact.end]));
    let after = skip_trivia(&after);
    let after = skip_trivia(after.strip_prefix(',').unwrap_or(after));
    let opens = before
        .match_indices('(')
        .any(|(at, _)| skip_trivia(&before[at + 1..]).is_empty());
    opens && after == ")"
}

/// The text after white space and comments.
fn skip_trivia(mut text: &str) -> &str {
    loop {
        text = text.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        let end = if text.starts_with("//") {
            text.find('\n')
        } else if text.starts_with("/*") {
            text.find("*/").map(|end| end + 2)
        } else {
            return text;
        };
        text = end.map_or("", |end| &text[end..]);
    }
}

fn branch(edits: &mut Edits, name: &str, text: &[u16], fact: &Fact) -> Result<(), String> {
    let key = fact.key();
    let hit = |value: bool| format!("{name}().probe()?.branch({key},{value})");
    let fresh = fact.condition.is_some_and(|condition| {
        slice(text, condition)
            .iter()
            .copied()
            .eq(fact.label.encode_utf16())
    });
    let Some(arms) = fact.arms.as_ref().filter(|_| fresh) else {
        return Err(format!("stale compiler positions: {key}"));
    };
    match *arms {
        Arms::If { yes, no } => {
            let end = match no {
                Some(_) => "}".to_owned(),
                None => format!("}}else{{{};}}", hit(false)),
            };
            edits.wrap(yes, format!("{{{};", hit(true)), end);
            if let Some(no) = no {
                edits.wrap(no, format!("{{{};", hit(false)), "}".to_owned());
            }
        }
        Arms::Conditional { yes, no } => {
            for (arm, value) in [(yes, true), (no, false)] {
                edits.wrap(arm, format!("({},(", hit(value)), "))".to_owned());
            }
        }
        // The left guard stays in place, so narrowing also applies inside the right side. Only
        // the evaluated right side is tagged. A skipped operand keeps its original value.
        Arms::Logical { right, and } => {
            edits.wrap(
                [fact.start, fact.end],
                format!("{name}().logical({key},{and},("),
                "))".to_owned(),
            );
            edits.wrap(right, format!("{name}().right(("), "))".to_owned());
        }
    }
    Ok(())
}

fn overlay(edits: &mut Edits, name: &str, fact: &Fact) {
    let Some(prop) = fact.prop.as_ref().filter(|prop| !prop.is_empty()) else {
        return;
    };
    let key = fact.key();
    if let Some(expr) = fact.expr {
        edits.wrap(
            expr,
            format!("{name}().overlay({key},()=>("),
            "))".to_owned(),
        );
    } else if let Some(at) = fact.insert_at {
        let value = format!(" {prop}={{{name}().overlay({key},()=>undefined)}}");
        edits.insert(at, false, value);
    }
}

/// Reports each committed value of the slots with a component of their own. Returns whether
/// there is one.
fn commits(edits: &mut Edits, name: &str, facts: &[Fact]) -> bool {
    let mut facts: Vec<&Fact> = facts.iter().collect();
    facts.sort_by_key(|fact| fact.start);
    let mut owners = BTreeSet::new();
    for fact in facts.iter().filter(|fact| fact.kind == "slot") {
        let (Some(after), Some(owner), Some(statement)) = (
            fact.after.filter(|after| *after != 0),
            fact.owner_block,
            fact.statement_start,
        ) else {
            continue;
        };
        let instance = format!("{name}Instance{owner}");
        if owners.insert(owner) {
            let declare = format!(";const {instance} = {name}Id();");
            edits.insert(statement, true, declare);
        }
        let inspect = format!(
            ";{name}Inspect({},{instance},{},{});",
            fact.key(),
            fact.label,
            fact.setter.as_deref().unwrap_or("null")
        );
        edits.insert(after, false, inspect);
    }
    !owners.is_empty()
}

fn is_typed(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(_, extension)| {
        matches!(extension, "ts" | "tsx" | "cts" | "mts" | "ctsx" | "mtsx")
    })
}

/// The text with a probe at each fact. All facts belong to one file.
pub fn instrument(text: &str, facts: &[Fact], helpers: Helpers) -> Result<String, String> {
    let Some(first) = facts.first() else {
        return Ok(text.to_owned());
    };
    let file = &first.file;
    // Avoid shadowing a name of the application.
    let digest = format!("{:x}", Sha256::digest(file));
    let mut name = format!("__duiTools_{}", &digest[..12]);
    while text.contains(&name) {
        name.push('_');
    }
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut edits = Edits::default();
    let mut ordered: Vec<&Fact> = facts.iter().collect();
    // At shared offsets the wrapper of a parent opens first and closes last.
    ordered.sort_by_key(|fact| (fact.start, Reverse(fact.end)));
    for fact in ordered {
        match fact.kind.as_str() {
            "branch" => branch(&mut edits, &name, &units, fact)?,
            "overlay" => overlay(&mut edits, &name, fact),
            _ => {}
        }
        if let Some((init, after)) = fact.slot() {
            let key = fact.key();
            if !is_sole_argument(&units, fact, init) {
                return Err(format!("slot initializer disagrees with compiler: {key}"));
            }
            edits.wrap(
                init,
                format!("{name}().initial({key},()=>("),
                "))".to_owned(),
            );
            let setter = fact.setter.as_deref().unwrap_or("null");
            let report = format!(";{name}().probe()?.slot({key},{},{setter});", fact.label);
            edits.insert(after, false, report);
        }
    }
    let commits = commits(&mut edits, &name, facts);
    if edits.0.is_empty() {
        return Ok(text.to_owned());
    }
    // Module directives keep their place at the top: everything else goes to the end.
    let edited = edits
        .apply(&units)
        .ok_or_else(|| format!("stale compiler positions: {file}"))?;
    let mut out = String::from_utf16_lossy(&edited);
    let typed = is_typed(file);
    if commits {
        let of = |annotation: &'static str| if typed { annotation } else { "" };
        let (string, unknown) = (of(": string"), of(": unknown"));
        out.push_str(&format!(
            "\nimport {{useId as {name}Id,useLayoutEffect as {name}Effect}} from \"react\";
function {name}Inspect(id{string}, instance{string}, value{unknown}, setter{unknown}) {{
  {name}Effect(() => {name}().probe()?.commit(id, instance, value, setter));
}}"
        ));
    }
    let runtime = if typed { helpers.typed } else { helpers.plain };
    out.push('\n');
    out.push_str(&runtime.replace("__duiTools", &name));
    Ok(out)
}

#[cfg(test)]
mod tests;
