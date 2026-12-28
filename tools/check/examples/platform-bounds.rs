//! Explicit native renderer diagnostics. Only HTML and model extraction launch the reference host.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
#[path = "platform_bounds/extract.rs"]
mod extract;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use serde_json::{Number, Value};
use std::{
    collections::HashMap,
    env, fmt, fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

// Keep the complete exported records in input order, including diagnostic fields.
struct Bounds(Vec<(String, Value)>);

impl<'de> Deserialize<'de> for Bounds {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Fields;
        impl<'de> de::Visitor<'de> for Fields {
            type Value = Bounds;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an exported bounds object")
            }
            fn visit_map<M: de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> std::result::Result<Bounds, M::Error> {
                let mut fields = Vec::new();
                while let Some((key, mut value)) = map.next_entry::<String, Value>()? {
                    if let Some(n) = value.as_f64() {
                        value = Value::Number(number(n));
                    }
                    fields.push((key, value));
                }
                Ok(Bounds(fields))
            }
        }
        d.deserialize_map(Fields)
    }
}
impl Serialize for Bounds {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.collect_map(self.0.iter().map(|(name, value)| (name, value)))
    }
}

fn number(n: f64) -> Number {
    if n.fract() == 0. && n.abs() <= 9_007_199_254_740_991. {
        Number::from(n as i64)
    } else {
        Number::from_f64(n).expect("finite exported coordinate")
    }
}

impl Bounds {
    fn field(&self, name: &str) -> Option<&Value> {
        self.0.iter().rev().find(|(k, _)| k == name).map(|(_, v)| v)
    }
    fn id(&self) -> Option<&Value> {
        self.field("id")
    }
    fn empty(&self) -> bool {
        ["width", "height"]
            .iter()
            .all(|name| self.field(name).and_then(Value::as_f64) == Some(0.))
    }
    fn coordinate(&self, name: &str) -> Option<f64> {
        match self.field(name)? {
            Value::Number(n) => n.as_f64(),
            Value::String(s) if s.trim().is_empty() => Some(0.),
            Value::String(s) => s.trim().parse().ok(),
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            Value::Null => Some(0.),
            Value::Array(_) | Value::Object(_) => None,
        }
    }
}

// A later export with the same id replaces the value at its first position.
struct Export<'a> {
    positions: HashMap<Option<&'a Value>, usize>,
    rows: Vec<&'a Bounds>,
}

impl<'a> Export<'a> {
    fn index(records: &'a [Bounds]) -> Self {
        let mut rows = Vec::new();
        let mut positions = HashMap::new();
        for record in records {
            let index = *positions.entry(record.id()).or_insert(rows.len());
            if index == rows.len() {
                rows.push(record);
            } else {
                rows[index] = record;
            }
        }
        Self { positions, rows }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report<'a> {
    compared: usize,
    swiftui_only: Vec<Option<&'a Value>>,
    differing: Vec<Difference<'a>>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Difference<'a> {
    Missing {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<&'a Value>,
        #[serde(rename = "missingInSwiftUI")]
        missing: bool,
    },
    Mismatch {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<&'a Value>,
        deltas: Deltas,
        #[serde(rename = "maxAbsDelta")]
        max: Number,
        web: &'a Bounds,
        swiftui: &'a Bounds,
    },
}

#[derive(Serialize)]
struct Deltas {
    x: Number,
    y: Number,
    width: Number,
    height: Number,
}

fn mismatch<'a>(web: &'a Bounds, swiftui: &'a Bounds) -> Option<Difference<'a>> {
    let delta = |name: &str| Some(swiftui.coordinate(name)? - web.coordinate(name)?);
    let values = [delta("x")?, delta("y")?, delta("width")?, delta("height")?];
    let max = values.into_iter().map(f64::abs).fold(0., f64::max);
    if !max.is_finite() || max <= 2. {
        return None;
    }
    let [x, y, width, height] = values.map(number);
    Some(Difference::Mismatch {
        id: web.id(),
        deltas: Deltas {
            x,
            y,
            width,
            height,
        },
        max: number(max),
        web,
        swiftui,
    })
}

fn compare<'a>(web: &'a [Bounds], swiftui: &'a [Bounds]) -> Report<'a> {
    let web = Export::index(web);
    let swiftui = Export::index(swiftui);
    let swiftui_only = swiftui
        .rows
        .iter()
        .map(|row| row.id())
        .filter(|id| !web.positions.contains_key(id))
        .collect();
    let mut report = Report {
        compared: 0,
        swiftui_only,
        differing: vec![],
    };
    for expected in web.rows {
        // Both dimensions must be zero to skip a replaced-control descendant.
        if expected.empty() {
            continue;
        }
        report.compared += 1;
        let id = expected.id();
        match swiftui.positions.get(&id) {
            None => report
                .differing
                .push(Difference::Missing { id, missing: true }),
            Some(&i) => report.differing.extend(mismatch(expected, swiftui.rows[i])),
        }
    }
    report
}

fn read(path: &Path) -> Result<Vec<Bounds>> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(serde_json::from_slice(&data).map_err(|e| format!("{}: {e}", path.display()))?)
}

fn run(web: &Path, swiftui: &Path, output: Option<&Path>) -> Result {
    let web = read(web)?;
    let swiftui = read(swiftui)?;
    let mut bytes = serde_json::to_vec_pretty(&compare(&web, &swiftui))?;
    bytes.push(b'\n');
    if let Some(path) = output {
        fs::write(path, bytes)?;
    } else {
        // The original console output appended a newline after the report.
        bytes.push(b'\n');
        io::stdout().lock().write_all(&bytes)?;
    }
    Ok(())
}

fn compare_args(args: &[std::ffi::OsString]) -> ExitCode {
    let usage = || {
        eprintln!("usage: platform-bounds compare WEB.json SwiftUI.json [--out report.json]");
        ExitCode::from(2)
    };
    let [web, swiftui, rest @ ..] = args else {
        return usage();
    };
    if web.is_empty() || swiftui.is_empty() {
        return usage();
    }
    let out = match rest {
        [flag, file, ..] if flag == "--out" && !file.is_empty() => Some(Path::new(file)),
        _ => None,
    };
    match run(Path::new(web), Path::new(swiftui), out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let result = match args.first().and_then(|s| s.to_str()) {
        Some("compare") => return compare_args(&args[1..]),
        Some("html") => extract::html(&args[1..]),
        Some("model") => extract::model(&args[1..]),
        _ => {
            eprintln!("usage: platform-bounds <compare|html|model> ...");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn report(web: Value, swiftui: Value) -> Result<Value> {
        let web = serde_json::from_value::<Vec<Bounds>>(web)?;
        let swiftui = serde_json::from_value::<Vec<Bounds>>(swiftui)?;
        Ok(serde_json::to_value(compare(&web, &swiftui))?)
    }

    #[test]
    fn last_record_wins_without_moving_the_id_or_skipping_a_single_zero_dimension() -> Result {
        let actual = report(
            json!([
                {"id":"a","width":0,"height":0},
                {"id":"b","width":0,"height":1},
                {"id":"zero","width":0,"height":0},
                {"id":"a","width":1,"height":0}
            ]),
            json!([{"id":"z"},{"id":"zero"},{"id":"x"},{"id":"z"}]),
        )?;
        assert_eq!(
            actual,
            json!({"compared":2,"swiftuiOnly":["z","x"],"differing":[
                {"id":"a","missingInSwiftUI":true},{"id":"b","missingInSwiftUI":true}
            ]})
        );
        Ok(())
    }

    #[test]
    fn strict_threshold_signed_deltas_and_export_metadata() -> Result {
        let web = json!([{"id":"a","x":10,"y":0,"width":15,"height":20,"role":"label"}]);
        let mut swiftui = json!([{"id":"a","x":8,"y":2,"width":17,"height":18}]);
        assert_eq!(
            report(web.clone(), swiftui.clone())?["differing"],
            json!([])
        );
        swiftui[0]["x"] = json!(7.75);
        let row = &report(web, swiftui)?["differing"][0];
        assert_eq!(row["maxAbsDelta"], 2.25);
        assert_eq!(
            row["deltas"],
            json!({"x":-2.25,"y":2,"width":2,"height":-2})
        );
        assert_eq!(row["web"]["role"], "label");
        Ok(())
    }

    #[test]
    fn reject_unreadable_exports_and_missing_arguments() {
        assert!(serde_json::from_str::<Vec<Bounds>>("{}").is_err());
        assert!(serde_json::from_str::<Vec<Bounds>>("[null]").is_err());
        assert_eq!(compare_args(&[]), ExitCode::from(2));
        assert_eq!(extract::model(&[]).expect("usage"), ExitCode::from(2));
        assert!(extract::html(&[]).is_err());
    }

    #[test]
    #[ignore = "opt-in Chrome reference renderer, run in the render-web job"]
    fn model_and_html_exports_agree_at_both_viewports() -> Result {
        let dir = env::temp_dir().join(format!("dui-bounds-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let result = exercise(&dir);
        fs::remove_dir_all(&dir)?;
        result
    }

    fn exercise(dir: &Path) -> Result {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../adapters/render-gpui/fixtures/schema-catchup");
        for (name, w, h, scheme, width, height) in [
            ("layered-fills", "1440", "920", "light", 120, 80),
            ("placeholder-dark", "390", "844", "dark", 260, 26),
        ] {
            let model = fixtures.join(format!("{name}.json"));
            let file = dir.join(format!("{name}.json"));
            let page = dir.join(format!("{name}.json.html"));
            let html = dir.join(format!("html/{name}.json"));
            assert_eq!(
                extract::model(&[
                    model.into(),
                    w.into(),
                    h.into(),
                    scheme.into(),
                    file.clone().into(),
                ])?,
                ExitCode::SUCCESS
            );
            assert_eq!(
                extract::html(&[
                    "--html".into(),
                    page.into(),
                    "--width".into(),
                    w.into(),
                    "--height".into(),
                    h.into(),
                    "--color-scheme".into(),
                    scheme.into(),
                    "--out".into(),
                    html.clone().into(),
                ])?,
                ExitCode::SUCCESS
            );
            assert_eq!(fs::read(&file)?, fs::read(&html)?);
            let boxes: Value = serde_json::from_slice(&fs::read(&file)?)?;
            assert_eq!(
                boxes[0],
                json!({"id":"dui-expand/root","x":0,"y":0,"width":width,"height":height})
            );
            let path = dir.join("report.json");
            run(&file, &html, Some(&path))?;
            let report: Value = serde_json::from_slice(&fs::read(path)?)?;
            assert_eq!(report["differing"], json!([]));
        }
        Ok(())
    }
}
