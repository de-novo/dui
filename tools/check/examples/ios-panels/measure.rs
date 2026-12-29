//! Measure complete light/dark pairs. A missing appearance keeps the
//! previous case but does not keep stale crops in the picture directory.
use super::{
    picture::{Picture, round},
    record::{Value, record},
    *,
};
use serde::{
    Deserialize, Serialize,
    de::{MapAccess, Visitor},
};
use serde_json::{ser::PrettyFormatter, value::RawValue};
use std::{collections::BTreeMap, fmt};
#[derive(Deserialize)]
struct Previous {
    cases: BTreeMap<String, Box<RawValue>>,
}
#[derive(Deserialize)]
struct Metadata {
    source: String,
    frame: Frame,
    labels: Vec<Label>,
}
#[derive(Deserialize)]
struct Label {
    text: String,
    frame: Frame,
    size: f64,
    weight: f64,
}
// Swift encodes keyed rectangles in host order. Keep that order when
// replacing the absolute coordinates with panel-relative ones.
struct Frame(Value);
impl<'de> Deserialize<'de> for Frame {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = Frame;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a rectangle in points")
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Frame, A::Error> {
                let mut frame = Value::object();
                while let Some((k, v)) = map.next_entry::<String, f64>()? {
                    frame.set(k, v);
                }
                Ok(Frame(frame))
            }
        }
        d.deserialize_map(Fields)
    }
}
fn near(n: f64) -> f64 {
    round(n * 1000.) / 1000.
}
fn label(label: Label, corner: &Value) -> Result<Value> {
    let Label {
        text,
        frame: Frame(mut frame),
        size,
        weight,
    } = label;
    let drawn = match near(weight) {
        0. => "regular",
        0.23 => "medium",
        0.3 => "semibold",
        0.4 => "bold",
        _ => return Err(format!("no name for the font weight {weight} of {text}").into()),
    };
    for axis in ["x", "y"] {
        frame.set(axis, near(frame[axis].number() - corner[axis].number()));
    }
    Ok(record![
        ("text", text),
        ("frame", frame),
        ("font", record![("pointSize", size), ("drawn", drawn)])
    ])
}
fn scene(p: &Picture, scale: f64, scheme: &str, one: &Value) -> Result<Value> {
    let frame = &one["frame"];
    let origin = [frame["x"].number(), frame["y"].number()];
    let window = match one["page"][scheme].text() {
        Some(page) => page.to_owned(),
        None => p.color(scale, origin, one["window"].coords())?,
    };
    let mut measured = Value::object();
    for (k, v) in one["points"].fields() {
        measured.set(k, p.color(scale, origin, v.coords())?);
    }
    for (group, prefix) in [("marks", ""), ("words", "words.")] {
        for (k, v) in one[group].fields() {
            measured.set(format!("{prefix}{k}"), p.mark(scale, origin, v.coords())?);
        }
    }
    Ok(record![("window", window), ("measured", measured)])
}
struct Screen<'a> {
    name: &'a str,
    scale: f64,
    device: &'a str,
    grip: Option<[f64; 4]>,
}
impl Screen<'_> {
    fn read(&self, id: &str, one: &Value, path: &Path, pictures: &Path) -> Result<Value> {
        let frame = &one["frame"];
        let [x, y, w, h] = ["x", "y", "width", "height"].map(|key| frame[key].number());
        let m = one["margin"].number();
        let status = one["statusBar"].number();
        let mut out = record![("states", Value::List(vec![]))];
        for (k, v) in one.fields() {
            if !matches!(
                k.as_str(),
                "frame" | "window" | "page" | "screen" | "statusBar" | "points" | "marks" | "words"
            ) {
                out.set(k, v);
            }
        }
        let mut scenes = Value::object();
        let scale = self.scale;
        for scheme in SCHEMES {
            let mut p = Picture::read(&screenshot(path, scheme))?;
            if let Some(grip) = self.grip {
                p.remove_grip(scale, grip);
            }
            scenes.set(
                scheme,
                scene(&p, scale, scheme, one).map_err(|e| format!("{id} {scheme}: {e}"))?,
            );
            p.cut(scale, [x - m, y - m, w + 2. * m, h + 2. * m], status)?
                .write(&pictures.join(format!("{id}-{scheme}@{scale}x.png")))?;
        }
        let Metadata {
            source,
            frame: Frame(told),
            labels,
        } = serde_json::from_slice(&fs::read(path.with_extension("json"))?)?;
        let lower = near(told["y"].number() - y);
        let sunk = lower > 0. && lower < 1.;
        let mut parts = Value::object();
        if status != 0. {
            parts.set("panel", &told);
        }
        if !labels.is_empty() && one["screen"].text().is_none() {
            parts.set(
                "labels",
                Value::List(
                    labels
                        .into_iter()
                        .map(|l| label(l, frame))
                        .collect::<Result<_>>()?,
                ),
            );
        }
        if !parts.fields().is_empty() {
            out.set("parts", parts);
        }
        if sunk {
            out.set("lower", lower);
        }
        out.set(
            "geometry",
            record![(
                "frame",
                record![
                    ("width", w),
                    ("height", if sunk { told["height"].number() } else { h })
                ]
            )],
        );
        let mut points = Value::object();
        for (k, v) in one["points"].fields() {
            let [x, y] = v.coords();
            points.set(k, record![("x", x), ("y", y)]);
        }
        out.set("points", points);
        out.set("scenes", scenes);
        Ok(record![("source", source)].extend(&out))
    }
    fn measure(&self, root: &Path, places: Value) -> Result<String> {
        let name = self.name;
        let output = root.join(format!("rules/controls/measured/{name}.v1.json"));
        let pictures = root.join("target").join(name).join("pictures");
        if pictures.exists() {
            fs::remove_dir_all(&pictures)?;
        }
        fs::create_dir_all(&pictures)?;
        let mut previous = if output.exists() {
            serde_json::from_slice::<Previous>(&fs::read(&output)?)?.cases
        } else {
            BTreeMap::new()
        };
        let mut cases = Value::object();
        let mut kept = Vec::new();
        let mut missing = Vec::new();
        let mut read = 0;
        for (id, one) in places.fields() {
            let path = root
                .join("target/ios-panels/screens")
                .join(one["screen"].text().unwrap_or(id));
            if SCHEMES.iter().all(|s| screenshot(&path, s).exists()) {
                cases.set(id, self.read(id, one, &path, &pictures)?);
                read += 1;
            } else if let Some(case) = previous.remove(id) {
                cases.set(id, Value::Recorded(case));
                kept.push(id.as_str());
            } else {
                missing.push(id.as_str());
            }
        }
        // Preserve the recorded table's historical source identifier.
        let source = format!(
            "Read by scripts/platforms/ios-panels-measure.mjs from pictures that scripts/platforms/ios-panels.mjs took of the screen of a simulated {} with iOS 26.5 in English",
            self.device
        );
        let table = record![("schemaVersion", 1), ("source", source), ("cases", cases)];
        let mut buf = Vec::new();
        table.serialize(&mut serde_json::Serializer::with_formatter(
            &mut buf,
            PrettyFormatter::with_indent(b" "),
        ))?;
        buf.push(b'\n');
        fs::write(output, buf)?;
        let names = |ids: Vec<&str>| {
            if ids.is_empty() {
                "none".to_owned()
            } else {
                ids.join(", ")
            }
        };
        Ok(format!(
            "{name}: read {read} panels; kept as recorded: {}; never taken: {}",
            names(kept),
            names(missing)
        ))
    }
}
fn screenshot(path: &Path, scheme: &str) -> PathBuf {
    let mut file = path.as_os_str().to_owned();
    file.push(format!("-{scheme}.png"));
    file.into()
}
pub(super) fn run(root: &Path) -> Result {
    let phone = Screen {
        name: "ios-panels",
        scale: 3.,
        device: "iPhone 17, 402 points wide,",
        grip: None,
    };
    let tablet = Screen {
        name: "ipad-panels",
        scale: 2.,
        device: "iPad Pro of 13 inches, 1032 points wide,",
        grip: Some([1002., 1346., 27., 27.]),
    };
    println!("{}", phone.measure(root, places::phone())?);
    println!("{}", tablet.measure(root, places::tablet())?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incomplete_pairs_keep_the_recorded_cases_in_probe_order() -> Result {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let screens = root.join("target/ios-panels/screens");
        let measured = root.join("rules/controls/measured");
        fs::create_dir_all(&screens)?;
        fs::create_dir_all(&measured)?;
        assert_eq!(places::phone().fields().len(), 104);
        assert_eq!(places::tablet().fields().len(), 13);
        for name in ["ios-panels", "ipad-panels"] {
            let file = format!("{name}.v1.json");
            let source = super::super::root()
                .join("rules/controls/measured")
                .join(&file);
            fs::copy(source, measured.join(file))?;
        }
        fs::write(screens.join("alert-light.png"), b"not a complete pair")?;
        run(root)?;
        for name in ["ios-panels", "ipad-panels"] {
            let path = format!("rules/controls/measured/{name}.v1.json");
            assert!(fs::read(root.join(&path))? == fs::read(super::super::root().join(path))?);
        }
        Ok(())
    }
    fn fixture(root: &Path) -> Result {
        let path = root.join("target/ios-panels/screens");
        fs::create_dir_all(&path)?;
        fs::create_dir_all(root.join("rules/controls/measured"))?;
        for scheme in SCHEMES {
            let file = fs::File::create(screenshot(&path.join("test"), scheme))?;
            let mut png = png::Encoder::new(file, 5, 5);
            png.set_color(png::ColorType::Rgb);
            let mut bytes = [255; 75];
            bytes[36..39].fill(0);
            png.write_header()?.write_image_data(&bytes)?;
        }
        fs::write(
            path.join("test.json"),
            r#"{"source":"case","frame":{"x":1,"y":1.333,"height":2.667,"width":3},"labels":[{"text":"OK","frame":{"height":2,"x":1.125,"y":2.25,"width":1},"size":12,"weight":0.3001}]}"#,
        )?;
        Ok(())
    }
    fn sample() -> Value {
        record![
            (
                "frame",
                record![("x", 1), ("y", 1), ("width", 3), ("height", 3)]
            ),
            ("window", [0, 0]),
            ("points", record![("center", [1, 1])]),
            ("words", record![("title", [0, 0, 3, 3])])
        ]
    }
    #[test]
    fn captures_offsets_labels_and_error_context() -> Result {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        fixture(root)?;
        let screen = Screen {
            name: "sample",
            scale: 1.,
            device: "fixture",
            grip: None,
        };
        let mut one = sample();
        let summary = screen.measure(root, record![("test", &one), ("untaken", sample())])?;
        assert_eq!(
            summary,
            "sample: read 1 panels; kept as recorded: none; never taken: untaken"
        );
        let output = fs::read(root.join("rules/controls/measured/sample.v1.json"))?;
        let table: serde_json::Value = serde_json::from_slice(&output)?;
        let case = &table["cases"]["test"];
        assert_eq!(case["lower"], 0.333);
        assert_eq!(case["geometry"]["frame"]["height"], 2.667);
        let label = &case["parts"]["labels"][0];
        assert_eq!(label["font"]["drawn"], "semibold");
        assert_eq!(label["frame"]["x"], 0.125);
        assert_eq!(label["frame"]["y"], 1.25);
        for scheme in SCHEMES {
            let measured = &case["scenes"][scheme]["measured"];
            assert_eq!(measured["center"], "#000000");
            assert_eq!(measured["words.title"]["area"], 1);
            assert!(
                root.join(format!("target/sample/pictures/test-{scheme}@1x.png"))
                    .exists()
            );
        }
        one.set("marks", record![("empty", [0, 0, 1, 1])]);
        assert_eq!(
            screen
                .measure(root, record![("test", one)])
                .expect_err("uniform mark")
                .to_string(),
            "test light: nothing is drawn at 0 0 1 1"
        );
        Ok(())
    }
    #[test]
    fn rejects_unnamed_weights() {
        let label_data = Label {
            text: "Title".into(),
            frame: Frame(record![]),
            size: 12.,
            weight: 0.5,
        };
        assert_eq!(
            label(label_data, &record![])
                .expect_err("weight")
                .to_string(),
            "no name for the font weight 0.5 of Title"
        );
    }
}
