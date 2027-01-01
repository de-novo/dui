//! The framework's own animated vectors as the converter writes them, next to what the Android
//! host read from their nodes (`vector-*` in fixtures/native-motion/android.json), for
//! crates/dui-core/tests/vector_motion.rs, which samples the model at the host's times. The
//! facts of each drawable are read from the framework's resources that layoutlib brings, as the
//! adapter reads an application's: the vector's named nodes with their attributes, the animators
//! of each target and the interpolators they name.
//!
//! The resources are those of DUI_ANDROID_HOST or target/android-host, where
//! scripts/platforms/android-host/setup.sh puts them. Without `--write` the values of the record are compared.
use super::{
    Result,
    json::{Json, obj, parse, read},
    native::{Native, call},
};
use regex::Regex;
use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

pub const USAGE: &str = "gpui-pictures vectors [--write]";
const OUTPUT: &str = "fixtures/native-motion/android-vectors.json";
const TAKES: &str = "fixtures/native-motion/android.json";
const SOURCE: &str =
    "https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/res/res/";
const RADIO: &str = "btn_radio_off_to_on_mtrl_animation";
/// The drawable starts on the frame after the call, which the host draws every 16 ms.
const LATE: f64 = 16.0;

fn from() -> Json {
    obj! {
        "syntax" => "theme", "text" => "animated-vector",
        "location" => obj! {
            "file" => "a", "line" => 1, "column" => 1, "start" => 0, "end" => 15
        },
    }
}

/// What a column of a take reads: the getter of VectorDrawable's node, the model's property and
/// the part of its value.
fn read_by(getter: &str) -> Result<(&'static str, &'static str)> {
    Ok(match getter {
        "getScaleX" => ("transform", "scaleX"),
        "getRotation" => ("transform", "rotation"),
        "getStrokeWidth" => ("strokeWidth", "value"),
        "getFillAlpha" => ("fillOpacity", "value"),
        "getTrimPathStart" => ("pathTrimStart", "value"),
        "getTrimPathEnd" => ("pathTrimEnd", "value"),
        "getTrimPathOffset" => ("pathTrimOffset", "value"),
        "length" => ("pathData", "length"),
        "left" => ("pathData", "left"),
        "top" => ("pathData", "top"),
        "right" => ("pathData", "right"),
        "bottom" => ("pathData", "bottom"),
        _ => return Err(format!("{getter}: no such getter").into()),
    })
}

/// XML as `{ type, arguments, children }`, with the `android:` attributes.
fn tree(text: &str) -> Result<Json> {
    let text = Regex::new(r"(?s)<!--.*?-->")?.replace_all(text, "");
    let tag = Regex::new(r"<(/?)([\w-]+)([^>]*?)(/?)>")?;
    let attribute = Regex::new(r#"android:(\w+)="([^"]*)""#)?;
    let mut open = vec![obj! { "children" => Json::Arr(Vec::new()) }];
    for found in tag.captures_iter(&text) {
        let kind = &found[2];
        if kind == "xml" {
            continue;
        }
        if found[1].is_empty() {
            let mut arguments = obj! {};
            for given in attribute.captures_iter(&found[3]) {
                arguments.set(&given[1], &given[2]);
            }
            open.push(obj! {
                "type" => kind, "arguments" => arguments, "children" => Json::Arr(Vec::new())
            });
            if found[4].is_empty() {
                continue;
            }
        }
        let node = open.pop().ok_or("an end without a start")?;
        let above = open.last_mut().ok_or("an end without a start")?;
        above.push("children", node);
    }
    let [root] = open.as_slice() else {
        return Err("an element without an end".into());
    };
    Ok(root["children"][0].clone())
}

/// The framework's resources.
struct Resources {
    root: PathBuf,
}

impl Resources {
    /// The resource that a reference such as `@android:drawable/name` names.
    fn named(&self, reference: &Json) -> Result<Json> {
        let reference = reference.str().ok_or("a resource without a name")?;
        let name = reference.strip_prefix('@').unwrap_or(reference);
        let name = name.strip_prefix("android:").unwrap_or(name);
        let file = self.root.join(format!("{name}.xml"));
        let text = fs::read_to_string(&file).map_err(|e| {
            let setup = "scripts/platforms/android-host/setup.sh brings the resources";
            format!("{}: {e}; {setup}", file.display())
        })?;
        tree(&text).map_err(|e| format!("{}: {e}", file.display()).into())
    }

    /// The facts of an animated vector: its targets, nodes and interpolators.
    fn vector(&self, name: &str) -> Result<Json> {
        let drawable = self.named(&format!("@drawable/{name}").into())?;
        let mut nodes = obj! {};
        name_nodes(&self.named(&drawable["arguments"]["drawable"])?, &mut nodes);
        let mut targets = Vec::new();
        let mut resources = obj! {};
        for target in drawable["children"].items() {
            let animation = self.named(&target["arguments"]["animation"])?;
            self.interpolators(&animation, &mut resources)?;
            targets.push(obj! {
                "name" => &target["arguments"]["name"], "animation" => animation
            });
        }
        Ok(obj! { "targets" => targets, "nodes" => nodes, "resources" => resources })
    }

    /// Adds the interpolators that are files of their own.
    fn interpolators(&self, animation: &Json, found: &mut Json) -> Result<()> {
        let reference = &animation["arguments"]["interpolator"];
        let name = reference
            .str()
            .and_then(|r| r.strip_prefix("@interpolator/"));
        if let Some(name) = name {
            found.set(name, self.named(reference)?);
        }
        for child in animation["children"].items() {
            self.interpolators(child, found)?;
        }
        Ok(())
    }
}

fn name_nodes(node: &Json, nodes: &mut Json) {
    let values = &node["arguments"];
    if let Some(name) = values["name"].str().filter(|name| !name.is_empty()) {
        nodes.set(
            name,
            obj! { "id" => name, "type" => &node["type"], "values" => values },
        );
    }
    for child in node["children"].items() {
        name_nodes(child, nodes);
    }
}

/// A path whose color ArgbEvaluator blends, as `valueType="colorType"` inflates it.
fn argb() -> Json {
    let fill = "#ff2196f3";
    obj! {
        "targets" => [obj! {
            "name" => "paint",
            "animation" => obj! {
                "type" => "objectAnimator",
                "arguments" => obj! {
                    "propertyName" => "fillColor", "valueFrom" => fill, "valueTo" => "#40ff5722",
                    "valueType" => "colorType", "duration" => "320",
                    "interpolator" => "@android:interpolator/linear",
                },
                "children" => Json::Arr(Vec::new()),
            },
        }],
        "nodes" => obj! {
            "paint" => obj! {
                "id" => "paint", "type" => "path",
                "values" => obj! { "fillColor" => fill, "pathData" => "M 0,0 l 1,0 l 0,1 z" },
            },
        },
        "resources" => obj! {},
    }
}

/// The number that an attribute says.
fn number(value: &str) -> Option<f64> {
    let digits = value.strip_prefix('-').unwrap_or(value);
    let is_number = digits.bytes().all(|c| c.is_ascii_digit() || c == b'.');
    is_number.then(|| value.parse().ok()).flatten()
}

/// The part of a take that a row holds.
struct Part {
    since: f64,
    until: f64,
}
const WHOLE: Part = Part {
    since: 0.0,
    until: f64::INFINITY,
};

impl Part {
    /// The values at the times of the drawable.
    fn of(&self, take: &Json) -> Json {
        let mut rows = Vec::new();
        for frame in take["frames"].items() {
            let time = frame[0].number();
            if time >= self.since + LATE && time < self.until {
                let mut row = frame.items().to_vec();
                row[0] = (time - self.since - LATE).into();
                rows.push(Json::Arr(row));
            }
        }
        Json::Arr(rows)
    }
}

/// What a row is made of: the facts, how far a value may be off and the nodes around the vector.
struct Given<'a> {
    name: &'a str,
    facts: Json,
    tolerance: f64,
    beside: &'a [&'a str],
}

struct Converter<'a> {
    native: Native<'a>,
}

impl Converter<'_> {
    /// The model style of a node from its attributes, as the adapter writes it.
    fn style(&self, node: &Json) -> Result<Json> {
        let mut facts = Vec::new();
        for (key, value) in node["values"].entries() {
            let text = value.str().unwrap_or_default();
            let value = if text.starts_with('#') {
                let color = "adapters/native-map/content-host.mts#colorOf";
                self.native.ask(color, [text])?
            } else {
                number(text).map_or_else(|| value.clone(), Json::from)
            };
            if key != "name" {
                facts.push(obj! {
                    "platform" => "Android", "path" => format!("R.attr.{key}"),
                    "value" => value, "from" => from(),
                });
            }
        }
        let converted = self.native.ask("convertElement", [Json::Arr(facts)])?;
        let plain = |one: &Json| obj! { "property" => &one["property"], "value" => &one["value"] };
        Ok(Json::Arr(
            converted["style"].items().iter().map(plain).collect(),
        ))
    }

    /// One row: the converted animations, the nodes they change and the host's values.
    fn row(&self, given: Given, take: &Json, part: &Part) -> Result<Json> {
        let Given {
            name,
            facts,
            tolerance,
            beside,
        } = given;
        let mut fact = obj! { "from" => from(), "platform" => "Android" };
        fact.extend(&facts);
        let options = obj! { "target" => "vector" };
        let convert = "adapters/native-map/offline-styles.mts#convertMotion";
        let answers = self
            .native
            .batch(vec![call(convert, [Json::Arr(vec![fact]), options])])?;
        let [converted] = answers.as_slice() else {
            return Err(format!("{name}: no answer").into());
        };
        if let Some(open) = converted["unresolved"].items().first() {
            return Err(format!("{name}: {}", open["reason"].shown()).into());
        }
        let mut columns = Vec::new();
        for column in take["columns"].items().iter().skip(1) {
            let column = column.str().unwrap_or_default();
            let (node, getter) = column.split_once('.').ok_or("a column without a getter")?;
            let (property, pick) = read_by(getter)?;
            columns.push(obj! { "node" => node, "property" => property, "pick" => pick });
        }
        let vector = facts["nodes"].or(&facts["transitions"][0]["drawable"]["nodes"]);
        let mut nodes = Vec::new();
        for (_, node) in vector.entries() {
            nodes.push(obj! { "id" => &node["id"], "style" => self.style(node)? });
        }
        for &id in beside {
            nodes.push(obj! { "id" => id, "style" => Json::Arr(Vec::new()) });
        }
        Ok(obj! {
            "name" => name, "fact" => facts, "nodes" => nodes,
            "animations" => &converted["animations"], "columns" => columns,
            "tolerance" => tolerance, "at" => part.of(take),
        })
    }

    fn vector(&self, name: &str, facts: &Json, take: &Json, reversed: bool) -> Result<Json> {
        let mut own = obj! { "motion" => "animatedVector" };
        own.extend(facts);
        own.set("reversed", reversed.then_some(true));
        let given = Given {
            name,
            facts: own,
            tolerance: 0.001,
            beside: &[],
        };
        self.row(given, take, &WHOLE)
    }

    /// The columns of the color take: red, green, blue and alpha of the path's fill.
    fn argb(&self, take: &Json) -> Result<Json> {
        let mut facts = obj! { "motion" => "animatedVector" };
        facts.extend(&argb());
        let given = Given {
            name: "vector-argb",
            facts,
            tolerance: 0.5,
            beside: &[],
        };
        let mut row = self.row(given, &obj! {}, &WHOLE)?;
        let column =
            |pick: &str| obj! { "node" => "paint", "property" => "fillPaint", "pick" => pick };
        row.set("columns", ["alpha", "red", "green", "blue"].map(column));
        row.set("at", WHOLE.of(take));
        Ok(row)
    }

    /// The animated selector of the host's take: unchecked to checked by the radio's animated
    /// vector, reversible, and its change to checked and back later.
    fn selector(&self, radio: &Json, take: &Json) -> Result<[Json; 2]> {
        let back = take["given"]["back"].number();
        let mut drawable = obj! { "motion" => "animatedVector" };
        drawable.extend(radio);
        let transitions = obj! {
            "fromId" => "off", "toId" => "on", "reversible" => true, "drawable" => drawable
        };
        let way = |state: &str, [start, end]: [&str; 2], part: Part| {
            let item = |id: &str| format!("item-{id}");
            let facts = obj! {
                "motion" => "animatedSelector", "transitions" => [&transitions],
                "fromId" => start, "toId" => end,
                "shown" => obj! {
                    "from" => item(start), "to" => item(end),
                    "transition" => "btn_radio_to_on_mtrl",
                },
            };
            let given = Given {
                name: &format!("vector-selector-reversible-{state}"),
                facts,
                tolerance: 0.001,
                beside: &["item-off", "item-on"],
            };
            self.row(given, take, &part)
        };
        let (there, again) = (
            Part {
                until: back,
                ..WHOLE
            },
            Part {
                since: back,
                ..WHOLE
            },
        );
        Ok([
            way("checked", ["off", "on"], there)?,
            way("unchecked", ["on", "off"], again)?,
        ])
    }

    fn rows(&self, resources: &Resources, takes: &Json) -> Result<Vec<Json>> {
        let radio = resources.vector(RADIO)?;
        let mut rows = Vec::new();
        for (end, reversed) in [("", false), ("-reversed", true)] {
            let name = format!("vector-{RADIO}{end}");
            rows.push(self.vector(&name, &radio, &takes[name.as_str()], reversed)?);
        }
        for drawable in [
            "btn_checkbox_unchecked_to_checked_mtrl_animation",
            "progress_indeterminate_anim_medium_material",
        ] {
            let name = format!("vector-{drawable}");
            let facts = resources.vector(drawable)?;
            rows.push(self.vector(&name, &facts, &takes[name.as_str()], false)?);
        }
        rows.extend(self.selector(&radio, &takes["vector-selector-reversible"])?);
        rows.push(self.argb(&takes["vector-argb"])?);
        Ok(rows)
    }
}

/// JSON with one row on each line.
fn written(rows: &[Json]) -> String {
    let rows: Vec<String> = rows
        .iter()
        .map(|row| format!("    {}", row.text()))
        .collect();
    let source = Json::from(SOURCE).text();
    format!(
        "{{\n  \"source\": {source},\n  \"rows\": [\n{}\n  ]\n}}\n",
        rows.join(",\n")
    )
}

pub fn run(repo: &Path, args: &[OsString]) -> Result<ExitCode> {
    let write = match args {
        [] => false,
        [arg] if arg == "--write" => true,
        _ => return Err(USAGE.into()),
    };
    let host = env::var_os("DUI_ANDROID_HOST").map(PathBuf::from);
    let host = host.unwrap_or_else(|| repo.join("target/android-host"));
    let resources = Resources {
        root: host.join("platform/res"),
    };
    let native = Native::new(repo);
    let takes = read(&repo.join(TAKES))?;
    let text = written(&Converter { native }.rows(&resources, &takes["takes"])?);
    let output = repo.join(OUTPUT);
    if write {
        fs::write(&output, text)?;
        println!("wrote {OUTPUT}");
    } else if read(&output)? != parse(&text)? {
        println!("{OUTPUT} differs. Run gpui-pictures vectors --write");
        return Ok(ExitCode::FAILURE);
    } else {
        println!("{OUTPUT}: same as recorded");
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resource_keeps_its_android_attributes_and_its_tree() {
        let text = r#"<?xml version="1.0"?>
<!-- <gone android:name="x"/> -->
<animated-vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:drawable="@drawable/a"><target android:name="p" tools:name="no"
        android:animation="@anim/b" /><set><item/></set></animated-vector>"#;
        let leaf = |kind: &str| obj! { "type" => kind, "arguments" => obj! {}, "children" => Json::Arr(Vec::new()) };
        let target = obj! { "name" => "p", "animation" => "@anim/b" };
        let expected = obj! {
            "type" => "animated-vector", "arguments" => obj! { "drawable" => "@drawable/a" },
            "children" => [
                leaf("target").with("arguments", target),
                leaf("set").with("children", [leaf("item")]),
            ],
        };
        assert_eq!(tree(text).expect("a tree"), expected);
        assert!(tree("<set><item/>").is_err());
        assert!(tree("<item/></set></set>").is_err());
    }

    #[test]
    fn a_part_starts_with_the_frame_after_the_call() {
        let take = obj! { "frames" => [[0.0, 1.0], [16.0, 2.0], [32.0, 3.0], [48.0, 4.0]] };
        let part = Part {
            since: 16.0,
            until: 48.0,
        };
        assert_eq!(part.of(&take), Json::from([[0.0, 3.0]]));
        assert_eq!(WHOLE.of(&take)[2], Json::from([32.0, 4.0]));
    }

    /// Everything but the framework's resources is in the repository, and the record holds the
    /// facts that were read from those.
    #[test]
    fn the_record_is_what_its_facts_and_the_takes_give() {
        let repo = &Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let record = read(&repo.join(OUTPUT)).expect("record");
        let takes = read(&repo.join(TAKES)).expect("takes");
        let rows = record["rows"].items();
        let facts = |at: usize| {
            let mut facts = rows[at]["fact"].clone();
            facts.take("motion");
            facts.take("reversed");
            facts
        };
        let names = |name: &str| takes["takes"][name].clone();
        let native = Native::new(repo);
        let converter = Converter { native };
        let mut made = Vec::new();
        for (at, reversed) in [(0, false), (1, true), (2, false), (3, false)] {
            let name = rows[at]["name"].str().expect("name");
            let row = converter.vector(name, &facts(at), &names(name), reversed);
            made.push(row.expect("row"));
        }
        let selector = converter.selector(&facts(0), &names("vector-selector-reversible"));
        made.extend(selector.expect("selector"));
        made.push(converter.argb(&names("vector-argb")).expect("colors"));
        assert_eq!(made.len(), rows.len());
        for (made, row) in made.iter().zip(rows) {
            assert_eq!(made, row, "{}", row["name"].shown());
        }
    }
}
