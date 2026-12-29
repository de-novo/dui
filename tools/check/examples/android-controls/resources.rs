use super::*;
use flate2::read::GzDecoder;
use regex::Regex;
use std::io::Read;

pub const PHASES: [&str; 3] = ["original", "alternate", "omitted"];
pub const STROKES: [(&str, &str, &str, [&str; 7]); 2] = [
    (
        "gap",
        "borderDashGap",
        "dashGap",
        ["3dp", "8dp", "", "0dp", "4dp", "1dp", "2dp"],
    ),
    (
        "dash",
        "borderDashLength",
        "dashWidth",
        ["7dp", "12dp", "", "0dp", "6dp", "1dp", "4dp"],
    ),
];
pub const TRIALS: [&str; 7] = ["one", "two", "omitted", "zero", "regular", "edge", "thin"];

#[derive(Clone, Copy)]
pub struct Group {
    pub layout: &'static str,
    pub property: &'static str,
    pub attr: &'static str,
    pub alternate: &'static str,
    pub drawable: Option<&'static str>,
}
impl Group {
    pub fn name(self, phase: &str) -> String {
        format!("{}_{}_{phase}", self.layout, self.attr.to_lowercase())
    }
    pub fn offset(self) -> bool {
        matches!(
            self.property,
            "initialScrollOffsetX" | "initialScrollOffsetY"
        )
    }
}

pub fn groups() -> Vec<Group> {
    let mut all = vec![];
    for (layout, file) in [
        ("dashed_stroke", "dashed"),
        ("dashed_stroke_round", "dashed_round"),
    ] {
        for (_, property, attr, values) in STROKES {
            all.push(Group {
                layout,
                property,
                attr,
                alternate: values[1],
                drawable: Some(file),
            });
        }
    }
    for (layout, property, attr, alternate) in [
        (
            "scroll_initial_x",
            "initialScrollOffsetX",
            "scrollX",
            "12dp",
        ),
        (
            "scroll_initial_y",
            "initialScrollOffsetY",
            "scrollY",
            "16dp",
        ),
        (
            "fading_edge",
            "scrollEdgeEffectLength",
            "fadingEdgeLength",
            "18dp",
        ),
        (
            "auto_size_step",
            "textFitStep",
            "autoSizeStepGranularity",
            "4sp",
        ),
        (
            "scrollbar_left",
            "scrollbarThickness",
            "scrollbarSize",
            "6dp",
        ),
    ] {
        all.push(Group {
            layout,
            property,
            attr,
            alternate,
            drawable: None,
        });
    }
    all
}
#[derive(Default)]
pub struct Resources {
    pub layouts: Vec<(String, String)>,
    pub drawables: Vec<(String, String)>,
    arrays: Option<String>,
}
impl Resources {
    pub fn write(&self, res: &Path) -> Result<()> {
        for (dir, rows) in [("layout", &self.layouts), ("drawable", &self.drawables)] {
            fs::create_dir_all(res.join(dir))?;
            for (name, xml) in rows {
                exclusive(&res.join(dir).join(format!("{name}.xml")), xml.as_bytes())?;
            }
        }
        if let Some(xml) = &self.arrays {
            fs::create_dir_all(res.join("values"))?;
            exclusive(&res.join("values/sizes.xml"), xml.as_bytes())?;
        }
        Ok(())
    }
}

fn source(dir: &str, name: &str) -> Result<String> {
    Ok(fs::read_to_string(
        root().join(RES).join(dir).join(format!("{name}.xml")),
    )?)
}

pub fn variants(xml: &str, g: Group) -> Result<[String; 3]> {
    let re = Regex::new(&format!(r#"\s+android:{}="([0-9]+)(dp|sp)""#, g.attr))?;
    let mut matches = re.captures_iter(xml);
    let err = format!("missing or duplicate {}", g.attr);
    let m = matches.next().ok_or(err.clone())?;
    ensure!(matches.next().is_none(), "{err}");
    let original = format!("{}{}", &m[1], &m[2]);
    ensure!(
        original != g.alternate && g.alternate.ends_with(&m[2]),
        "invalid alternate {}",
        g.attr
    );
    Ok([
        xml.into(),
        xml.replacen(&m[0], &m[0].replace(&original, g.alternate), 1),
        xml.replacen(&m[0], "", 1),
    ])
}

pub fn lengths() -> Result<Resources> {
    let mut res = Resources::default();
    for g in groups() {
        let layout = source("layout", g.layout)?;
        let xml = if let Some(file) = g.drawable {
            source("drawable", file)?
        } else {
            layout.clone()
        };
        for (phase, mut text) in PHASES.into_iter().zip(variants(&xml, g)?) {
            let name = g.name(phase);
            if let Some(file) = g.drawable {
                res.drawables.push((name.clone(), text));
                text = layout.replacen(
                    &format!("@drawable/{file}"),
                    &format!("@drawable/{name}"),
                    1,
                );
                ensure!(text != layout, "missing drawable {file}");
            }
            res.layouts.push((name, text));
        }
    }
    Ok(res)
}

fn replace(xml: &str, key: &str, value: &str) -> Result<String> {
    let re = Regex::new(&format!(r#"android:{key}="[^"]+""#))?;
    ensure!(re.find_iter(xml).count() == 1, "missing or duplicate {key}");
    let attr = if value.is_empty() {
        String::new()
    } else {
        format!("android:{key}=\"{value}\"")
    };
    Ok(re.replace(xml, regex::NoExpand(&attr)).into_owned())
}

pub fn sizing() -> Result<Resources> {
    let mut res = Resources::default();
    let original = source("layout", "auto_size_step")?;
    let presets = source("layout", "auto_size_presets")?;
    for width in [104, 132] {
        let text = replace(&original, "layout_width", &format!("{width}dp"))?;
        let preset = replace(&presets, "layout_width", &format!("{width}dp"))?;
        let mut group =
            |prefix: &str, xml: &str, key: &str, changes: &[(&str, &str)]| -> Result<()> {
                for (phase, amount) in changes {
                    res.layouts.push((
                        format!("{prefix}_{width}_{phase}"),
                        replace(xml, key, amount)?,
                    ));
                }
                Ok(())
            };
        let pair = |a, b| [("one", a), ("two", b), ("omitted", "")];
        group(
            "step",
            &text,
            "autoSizeStepGranularity",
            &[
                ("one", "7sp"),
                ("two", "4sp"),
                ("omitted", ""),
                ("edge", "1px"),
                ("large", "64sp"),
            ],
        )?;
        group(
            "preset",
            &preset,
            "autoSizePresetSizes",
            &[
                ("one", "@array/sizes"),
                ("two", "@array/second"),
                ("edge", "@array/single"),
                ("omitted", ""),
            ],
        )?;
        group(
            "mode",
            &text,
            "autoSizeTextType",
            &[("uniform", "uniform"), ("none", "none"), ("omitted", "")],
        )?;
        group("min", &text, "autoSizeMinTextSize", &pair("11sp", "13sp"))?;
        group("max", &text, "autoSizeMaxTextSize", &pair("16sp", "17sp"))?;
        let plain = replace(&text, "autoSizeTextType", "")?.replacen(
            "/>",
            r#"android:textSize="14sp" />"#,
            1,
        );
        if width == 132 {
            group("minpx", &text, "autoSizeMinTextSize", &pair("18px", "22px"))?;
            group("maxpx", &text, "autoSizeMaxTextSize", &pair("28px", "34px"))?;
            group("fontpx", &plain, "textSize", &pair("18px", "22px"))?;
        }
        group("font", &plain, "textSize", &pair("11sp", "13sp"))?;
    }
    let ladder = replace(&original, "layout_width", "144dp")?;
    for (phase, stride) in [
        ("one", "1px"),
        ("two", "2px"),
        ("omitted", ""),
        ("logical", "1dp"),
    ] {
        res.layouts.push((
            format!("device_144_{phase}"),
            replace(&ladder, "autoSizeStepGranularity", stride)?,
        ));
    }
    for (name, attr, value) in [
        ("zero", "autoSizeStepGranularity", "0sp"),
        ("negative", "autoSizeStepGranularity", "-2sp"),
        ("range", "autoSizeMaxTextSize", "10sp"),
        ("minimum", "autoSizeMinTextSize", "0sp"),
    ] {
        res.layouts
            .push((format!("invalid_{name}"), replace(&original, attr, value)?));
    }
    let shape = source("drawable", "dashed")?;
    let stroke = source("layout", "dashed_stroke")?;
    let mut turns = vec![];
    for (kind, _, attr, values) in STROKES {
        for (phase, value) in TRIALS.into_iter().zip(values) {
            for (prefix, width) in [("", "2dp"), ("wide_", "4dp")] {
                if width == "4dp" && phase == "thin" {
                    continue;
                }
                let name = format!("{prefix}{kind}_{phase}");
                let amount = if name == "wide_dash_regular" {
                    "8dp"
                } else {
                    value
                };
                res.drawables.push((
                    name.clone(),
                    replace(&replace(&shape, "width", width)?, attr, amount)?,
                ));
                let xml = replace(&stroke, "background", &format!("@drawable/{name}"))?;
                if prefix.is_empty() {
                    turns.push((
                        format!("turn_{name}"),
                        replace(
                            &replace(&xml, "layout_width", "91dp")?,
                            "layout_height",
                            "68dp",
                        )?,
                    ));
                }
                res.layouts.push((name, xml));
            }
        }
    }
    res.layouts.extend(turns);
    for (label, width, text, sizes) in [
        ("ordinary", 144, "Grows by steps", &["19", "20.5", "21"][..]),
        ("preset", 132, "Preset sizes", &["24"][..]),
    ] {
        for size in sizes {
            for (phase, flag) in [("one", "true"), ("two", "false"), ("omitted", "")] {
                let attr = if flag.is_empty() {
                    String::new()
                } else {
                    format!(" android:includeFontPadding=\"{flag}\"")
                };
                let xml = format!(
                    r#"<TextView xmlns:android="http://schemas.android.com/apk/res/android" android:layout_width="{width}dp" android:layout_height="40dp" android:maxLines="1" android:text="{text}" android:textSize="{size}sp"{attr}/>
"#
                );
                res.layouts.push((
                    format!("fixed_{label}_{}_{phase}", size.replace('.', "p")),
                    xml,
                ));
            }
        }
    }
    res.arrays=Some(concat!(r#"<resources><array name="sizes"><item>12sp</item><item>17sp</item><item>40sp</item></array>"#,r#"<array name="second"><item>30sp</item><item>14sp</item><item>11sp</item><item>14sp</item></array>"#,r#"<array name="single"><item>10sp</item></array></resources>"#,"\n").into());
    Ok(res)
}

fn xml_files(root: &Path, dir: &Path, files: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            xml_files(root, &path, files)?;
        } else if path.extension().is_some_and(|s| s == "xml") {
            files.push(
                path.strip_prefix(root)?
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
    Ok(())
}

pub fn baseline(res: &Path) -> Result<Inputs> {
    let mut files = vec![];
    xml_files(res, res, &mut files)?;
    files.sort();
    let mut digest = Sha256::new();
    for file in &files {
        digest.update(file);
        digest.update([0]);
        digest.update(fs::read(res.join(file))?);
        digest.update([0]);
    }
    ensure!(
        format!("{:x}", digest.finalize())
            == "e6149a70b02a0ee3c25a2ea04bdf0dab10670caff14a2b4e7e090935aef549ed",
        "Android sizing resources differ from the recorded inputs"
    );
    let mut bytes = vec![];
    GzDecoder::new(fs::File::open(
        root()
            .join(GPUI)
            .join("fixtures/android-sizing/before.json.gz"),
    )?)
    .take(512 * 1024 + 1)
    .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 512 * 1024
            && hash(&bytes) == "36f111c38baf18bb5c48570f2848188eec5277ed9ec0dbc56d8d139cd4a29d02",
        "invalid baseline archive"
    );
    #[derive(serde::Deserialize)]
    struct Recorded {
        xml: String,
        node: Box<serde_json::value::RawValue>,
    }
    let rows: Vec<(String, Recorded)> = serde_json::from_slice(&bytes)?;
    let mut inputs = Inputs::new();
    for (name, recorded) in rows {
        ensure!(
            recorded.xml == fs::read_to_string(res.join(format!("layout/{name}.xml")))?,
            "invalid baseline {name}"
        );
        let data = entry(&recorded.xml, &recorded.node)?;
        ensure!(inputs.insert(name, data).is_none(), "duplicate baseline");
    }
    ensure!(
        inputs.len() == files.iter().filter(|f| f.starts_with("layout/")).count(),
        "missing layout"
    );
    Ok(inputs)
}
