use super::*;
use wire::Wire;
mod audit;
mod compare;
mod model;
mod resets;
#[cfg(test)]
mod tests;
mod variants;
use model::{document, remove};
const RADIUS: &str = "overflowClipRadius";
const GROUPS: [(&str, &str, i32, i32, i32, i32); 7] = [
    ("clip", RADIUS, 16, 32, 100, 80),
    ("field", RADIUS, 16, 32, 100, 80),
    ("round", RADIUS, 0, 32, 100, 80),
    ("gap", "borderDashGap", 3, 8, 90, 50),
    ("dash", "borderDashLength", 7, 12, 90, 50),
    ("size", "listMarkerSize", 12, 16, 100, 32),
    ("space", "listMarkerGap", 6, 12, 100, 32),
];
#[derive(Clone, serde::Serialize)]
struct Case {
    kind: &'static str,
    property: &'static str,
    name: String,
    phase: &'static str,
    amount: i32,
    width: i32,
    height: i32,
}
impl Case {
    fn arm(&self) -> bool {
        matches!(self.phase, "one" | "two")
    }
    fn stroke(&self) -> bool {
        matches!(self.kind, "gap" | "dash")
    }
    fn marker(&self) -> bool {
        matches!(self.kind, "size" | "space")
    }
    fn other(&self) -> &'static str {
        if self.phase == "one" { "two" } else { "one" }
    }
    fn widths(&self) -> &'static [i32] {
        if self.stroke() { &[2, 4, 10] } else { &[2] }
    }
    fn resets(&self) -> &'static [&'static str] {
        if self.kind == "clip" {
            &["token", "inherit"]
        } else {
            &["auto"]
        }
    }
}
fn cases() -> Vec<Case> {
    let mut cases = vec![];
    for (kind, property, one, two, width, height) in GROUPS {
        for (phase, amount) in [
            ("one", one),
            ("two", two),
            ("omitted", -1),
            ("zero", 0),
            ("eight", 8),
        ] {
            if phase == "eight" && kind != "size" {
                continue;
            }
            cases.push(Case {
                kind,
                property,
                name: format!("{kind}_{phase}"),
                phase,
                amount,
                width,
                height,
            });
        }
    }
    cases
}
fn originals() -> impl Iterator<Item = Case> {
    cases()
        .into_iter()
        .filter(|c| c.arm() && (c.stroke() || matches!(c.kind, "clip" | "round")))
}
fn forms() -> impl Iterator<Item = &'static str> {
    sizing::ORDINARY
        .into_iter()
        .take(21)
        .chain(["sp"])
        .chain(UNITS)
        .chain(["clamp"])
}
fn form(unit: &str) -> String {
    if unit == "clamp" {
        unit.into()
    } else {
        format!("length:{unit}")
    }
}
pub fn resources(out: &Path, reset: bool) -> Result<()> {
    fs::create_dir_all(out.join("res/layout"))?;
    let mut rows = String::new();
    if reset {
        for c in originals().filter(|c| c.phase == "one") {
            let api = match c.kind {
                "clip" => "scope",
                "round" => "outline",
                other => other,
            };
            for &stroke in c.widths() {
                let name = format!("{}_{stroke}", c.kind);
                for arm in cases()
                    .iter()
                    .filter(|arm| arm.kind == c.kind && (arm.arm() || arm.phase == "omitted"))
                {
                    rows.push_str(&format!(
                        "{name}_{}\t{api}\t{}\t{}\t{}\t{stroke}\t{}\n",
                        arm.phase, arm.amount, c.width, c.height, arm.amount
                    ));
                }
                if c.stroke() {
                    let (one, two) = match (stroke, c.kind) {
                        (2, "gap") => (4, 2),
                        (2, "dash") => (6, 4),
                        (_, "gap") => (stroke, stroke),
                        _ => (stroke * 2, stroke * 2),
                    };
                    rows.push_str(&format!(
                        "{name}_regular\t{api}\t{one}\t{}\t{}\t{stroke}\t{two}\n",
                        c.width, c.height
                    ));
                }
            }
        }
    } else {
        for c in cases() {
            rows.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                c.name, c.kind, c.amount, c.width, c.height
            ));
        }
    }
    exclusive(&out.join("shapes.tsv"), rows.as_bytes())
}
fn issues(r: &V) -> Result<Vec<V>> {
    let mut issues = vec![];
    for k in ["open", "unresolved", "unrenderable"] {
        issues.extend_from_slice(list(&r[k])?);
    }
    if issues.is_empty() {
        ready(r)?;
    }
    Ok(issues)
}
pub fn run(mode: &str, dir: &Path, renderer: &Renderer) -> Result<()> {
    type Measure = fn(&Path, Screen, &Renderer) -> Result<Vec<V>>;
    let (file, measure): (&str, Measure) = match mode {
        "shapes-compare" => ("results", compare::measure),
        "shapes-replay" => ("variants", variants::measure),
        "shapes-reset-compare" => ("resets", resets::measure),
        "shapes-audit" => return audit::audit(dir).map(drop),
        "shapes-findings" => return audit::findings(dir),
        _ => return Err("unknown shape command".into()),
    };
    let mut rows = vec![];
    for screen in WINDOWS {
        rows.extend(measure(dir, screen, renderer)?);
        wire::write(&dir.join(format!("{file}.json")), &rows, file == "variants")?;
        println!("{} {} measurements", key(screen), rows.len());
    }
    Ok(())
}
