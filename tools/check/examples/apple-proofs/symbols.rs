//! Validate the complete set of two symbols, two screens and two scales.
use super::*;
use serde::{Deserialize, Serialize};
pub(super) const HEADER: &str =
    "id\tsdk\tgpui\tremoved\tover2\tmaxRGB\tsquare\tedges\tnative\tdrawn\tjoint";
const SCREENS: [(usize, usize); 2] = [(390, 844), (1440, 920)];
const MODES: [&str; 2] = ["monochrome", "hierarchical"];
const NOTE: &str = "shown in modes (two symbols, both widths and scales)";
pub(super) fn home() -> PathBuf {
    evidence("apple-symbol-modes")
}
#[derive(Deserialize, Serialize, Clone)]
pub(super) struct Row {
    pub id: String,
    series: String,
    variant: String,
    pub width: usize,
    pub height: usize,
    pub scale: usize,
    index: usize,
    pub facts: Value,
}
impl Row {
    pub fn redraw(&self) -> bool {
        !matches!(self.variant.as_str(), "off" | "absent")
    }
    pub fn baseline(&self) -> String {
        self.with_variant(if self.variant == "default" {
            "absent"
        } else {
            "off"
        })
    }
    fn with_variant(&self, v: &str) -> String {
        format!(
            "{}-{}-{}-{}-{v}",
            self.series, self.width, self.scale, self.index
        )
    }
    fn mode(&self) -> bool {
        MODES.contains(&self.series.as_str())
    }
    pub fn target(&self) -> bool {
        self.mode()
            && self.variant != "off"
            && self.variant != self.series
            && !(self.series == "monochrome" && self.variant == "reset")
    }
    fn cell(&self) -> String {
        if self.series == "tint" {
            return "style.contentTintColor=none".into();
        }
        format!(
            "style.symbolRenderingMode={}",
            if self.variant == "reset" {
                "automatic"
            } else {
                &self.variant
            }
        )
    }
    fn check(&self) -> Result {
        let v = self.variant.as_str();
        let variants: &[&str] = match self.series.as_str() {
            "hierarchical" | "monochrome" => &["off", "reset", "monochrome", "hierarchical"],
            "resizable" => &["off", "reset"],
            "tint" => &["off", "reset", "absent", "default"],
            _ => return Err("unknown symbol series".into()),
        };
        require!(
            self.id == self.with_variant(v)
                && variants.contains(&v)
                && SCREENS.contains(&(self.width, self.height))
                && (1..=2).contains(&self.scale)
                && self.index < 2,
            self.id
        );
        let ink = if self.index == 0 {
            json!([184, 56, 113, 255])
        } else {
            json!([62, 143, 206, 255])
        };
        let fact = |path: &str, value: Value| json!({"platform":"macOS","path":path,"value":value});
        let f = &self.facts;
        let mut child = Vec::new();
        let (width, height) = if self.series == "tint" {
            require!(
                f["template"].as_str().is_some_and(|s| !s.is_empty())
                    && f["name"].is_null()
                    && f["parent"] == json!([]),
                self.id
            );
            child.push(fact("AppKit.NSImage.template", json!(true)));
            let tint = "AppKit.NSImageView.contentTintColor";
            if matches!(v, "off" | "reset") {
                child.push(fact(tint, ink));
            }
            if matches!(v, "default" | "reset") {
                child.push(fact(tint, Value::Null));
            }
            (100., 100.)
        } else {
            let resize = self.series == "resizable";
            let (name, w, h) = if self.index == 1 {
                ("square.stack.3d.up.fill", 124.5, 133.)
            } else if resize {
                ("person.3.sequence.fill", 217., 109.)
            } else {
                ("person.2.fill", 158.5, 109.)
            };
            let mode = "SwiftUICore.View.symbolRenderingMode(_:)";
            let parent = if resize { "hierarchical" } else { &self.series };
            require!(
                f["name"] == name
                    && f["resizable"] == resize
                    && f["parent"] == json!([fact(mode, json!(parent))]),
                self.id
            );
            child.push(fact(
                "SwiftUICore.View.font(_:)",
                json!({"size":{"unit":"dp","value":100}}),
            ));
            child.push(fact("SwiftUICore.View.foregroundColor(_:)", ink));
            if v != "off" {
                child.push(fact(
                    mode,
                    if v == "reset" { Value::Null } else { json!(v) },
                ));
            }
            (w, h)
        };
        require!(
            f["width"].as_f64() == Some(width)
                && f["height"].as_f64() == Some(height)
                && f["child"] == Value::Array(child),
            self.id
        );
        Ok(())
    }
}
pub(super) fn check_rows(rows: &[Row]) -> Result {
    let mut seen = BTreeSet::new();
    for row in rows {
        row.check()?;
        require!(seen.insert(&row.id), row.id);
    }
    require!(
        seen.len() == SCREENS.len() * 2 * 2 * (4 + 4 + 2 + 4),
        "incomplete SDK series"
    );
    Ok(())
}
pub(super) fn rows() -> Result<Vec<Row>> {
    let rows = fs::read_to_string(home().join("facts.jsonl"))?
        .trim_end()
        .lines()
        .map(serde_json::from_str)
        .collect::<serde_json::Result<Vec<Row>>>()?;
    check_rows(&rows)?;
    Ok(rows)
}
pub(super) fn plan() -> Result {
    let rows = rows()?;
    let mut actions = json!({});
    let mut cells = json!({});
    for r in &rows {
        cells[&r.series][&r.variant] = json!(r.cell());
        actions[&r.id] = json!({"baseline":r.baseline(),"redraw":r.redraw()});
    }
    println!(
        "{}",
        json!({"screens":SCREENS,"rows":rows,"actions":actions,"cells":cells,"tool":std::env::current_exe()?})
    );
    Ok(())
}
#[derive(Clone)]
pub(super) struct Score {
    pub id: String,
    pub sdk: String,
    pub gpui: String,
    pub removed: String,
    pub over: usize,
    pub peak: usize,
    pub square: usize,
    pub edges: usize,
    pub native: usize,
    pub drawn: usize,
    pub joint: usize,
}
impl Score {
    pub fn line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.id,
            self.sdk,
            self.gpui,
            self.removed,
            self.over,
            self.peak,
            self.square,
            self.edges,
            self.native,
            self.drawn,
            self.joint
        )
    }
}
pub(super) fn scores(file: &str) -> Result<Vec<Score>> {
    let data = fs::read_to_string(home().join(file))?;
    let mut lines = data.trim_end().lines();
    require!(lines.next() == Some(HEADER), "bad symbol header");
    lines
        .map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            require!(fields.len() == 11, "bad symbol score");
            for hash in &fields[1..3] {
                require!(
                    hash.len() == 64
                        && hash
                            .bytes()
                            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
                    "invalid digest"
                );
            }
            for n in &fields[4..] {
                require!(n.bytes().all(|b| b.is_ascii_digit()), "invalid count");
            }
            Ok(Score {
                id: fields[0].into(),
                sdk: fields[1].into(),
                gpui: fields[2].into(),
                removed: fields[3].into(),
                over: fields[4].parse()?,
                peak: fields[5].parse()?,
                square: fields[6].parse()?,
                edges: fields[7].parse()?,
                native: fields[8].parse()?,
                drawn: fields[9].parse()?,
                joint: fields[10].parse()?,
            })
        })
        .collect()
}
pub(super) fn findings(rows: &[Row], scores: &[Score]) -> Result<Value> {
    check_rows(rows)?;
    let by_id: BTreeMap<_, _> = scores.iter().map(|s| (&s.id, s)).collect();
    require!(
        by_id.len() == scores.len() && rows.len() == scores.len(),
        "duplicate or incomplete scores"
    );
    let mut cells = json!({});
    for (r, s) in rows.iter().zip(scores) {
        require!(
            r.id == s.id && s.peak <= 255 && s.joint <= s.native.min(s.drawn),
            r.id
        );
        let lookup = |name: &String| by_id.get(name).copied().ok_or("missing baseline");
        if r.redraw() {
            require!(s.removed == lookup(&r.baseline())?.gpui, r.id);
        } else {
            require!(s.removed == "-", r.id);
        }
        if r.series == "tint" && r.variant == "reset" {
            require!(s.sdk == lookup(&r.with_variant("absent"))?.sdk, r.id);
        }
        if r.mode() {
            require!(s.edges == 0 && s.square < 4 * r.scale, r.id);
            if r.target() {
                require!(
                    s.joint > 8 && s.joint as f64 >= 0.85 * s.native.max(s.drawn) as f64,
                    r.id
                );
                cells[format!("swiftui-symbols {}", r.cell())] = json!(NOTE);
            } else {
                require!([s.native, s.drawn, s.joint] == [0; 3], r.id);
            }
        } else if r.series == "resizable" || r.variant != "off" {
            require!(s.edges > 8, format!("{} negative changed", r.id));
            if r.variant == "reset" {
                require!(s.native > 8 && s.drawn > 8, r.id);
            }
            if r.variant == "default" {
                require!(s.native == 0 && s.drawn == 0, r.id);
            }
        }
    }
    Ok(cells)
}
pub(super) fn archive() -> Result {
    let rows = rows()?;
    let first = scores("scores.tsv")?;
    let repeat = scores("repeat.tsv")?;
    let cells = findings(&rows, &first)?;
    require!(
        findings(&rows, &repeat)? == cells && read(home().join("proofs.json"))?["cells"] == cells,
        "different symbol findings"
    );
    for (a, b) in first.iter().zip(repeat) {
        require!(a.gpui == b.gpui, a.id);
    }
    Ok(())
}

pub(super) fn check_input() -> Result {
    let rows: Vec<Row> = serde_json::from_reader(std::io::stdin())?;
    check_rows(&rows)
}

// Keep the declaration order of the recorded proof, independent of JSON map sorting.
pub(super) fn proof(cells: &Value) -> Result<String> {
    #[derive(Serialize)]
    struct Entry {
        host: &'static str,
        source: &'static str,
        options: [String; 0],
    }
    #[derive(Serialize)]
    struct Cells<'a> {
        #[serde(rename = "swiftui-symbols style.symbolRenderingMode=automatic")]
        automatic: &'a str,
        #[serde(rename = "swiftui-symbols style.symbolRenderingMode=monochrome")]
        monochrome: &'a str,
        #[serde(rename = "swiftui-symbols style.symbolRenderingMode=hierarchical")]
        hierarchical: &'a str,
    }
    #[derive(Serialize)]
    struct Proof<'a> {
        hosts: BTreeMap<&'static str, Entry>,
        cells: Cells<'a>,
    }
    let host = "swiftui-symbols";
    let entry = Entry {
        host,
        source: "SwiftUI ImageRenderer, macOS 26.5 (25F71), Xcode 26.6 (17F113), SDK 26.5, .github/pr-evidence/apple-symbol-modes/host.swift",
        options: [],
    };
    let note = |mode: &str| {
        cells[format!("{host} style.symbolRenderingMode={mode}")]
            .as_str()
            .ok_or("missing symbol mode")
    };
    let proof = Proof {
        hosts: BTreeMap::from([(host, entry)]),
        cells: Cells {
            automatic: note("automatic")?,
            monochrome: note("monochrome")?,
            hierarchical: note("hierarchical")?,
        },
    };
    Ok(format!("{}\n", serde_json::to_string_pretty(&proof)?))
}
