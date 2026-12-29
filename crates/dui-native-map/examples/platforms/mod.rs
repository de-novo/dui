//! Apple, GTK, Flutter and shared conversions through the shipped converters.
//! Rust holds every input and expected value. The host and the comparisons are
//! those of the Android proofs. Run after npm run build:native-map.
use crate::android_proofs::{
    batch, call, check, equal, known, list, num, ordered, root, same, says, undef, word,
};
use serde::Serialize;
use serde_json::{Map, Value as V, json};
use sha2::{Digest as _, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    sync::{Mutex, PoisonError},
};

const NULL: V = V::Null;

/// What `json!` takes, so a helper accepts words, numbers and models alike.
trait Js: Serialize {}
impl<T: Serialize + ?Sized> Js for T {}

/// A recorded file of the repository, which is read once.
fn read(path: &str) -> &'static V {
    static FILES: Mutex<BTreeMap<String, &'static V>> = Mutex::new(BTreeMap::new());
    let mut files = FILES.lock().unwrap_or_else(PoisonError::into_inner);

    (files
        .entry(path.into())
        .or_insert_with(|| Box::leak(Box::new(crate::android_proofs::read(path))))) as _
}

/// An argument that a call leaves out has its usual value.
fn preset(v: impl Js, usual: impl Js) -> V {
    let v = json!(v);
    if v.get("$undefined").is_some() {
        json!(usual)
    } else {
        v
    }
}

/// The fields of `more` replace those of `base`. Nothing to add is null.
fn with(mut base: V, more: V) -> V {
    if !known(&base) {
        base = json!({});
    }
    if let (Some(to), V::Object(more)) = (base.as_object_mut(), more)
        && !more.contains_key("$undefined")
    {
        to.extend(more);
    }
    base
}

/// Leaves a missing value out of what the host gets.
fn sent(v: &V) -> V {
    if v.is_null() { undef() } else { v.clone() }
}

/// A value counts as in a JavaScript condition.
fn truthy(v: &V) -> bool {
    match v {
        V::Null => false,
        V::Bool(b) => *b,
        V::Number(n) => n.as_f64() != Some(0.),
        V::String(s) => !s.is_empty(),
        V::Array(_) => true,
        V::Object(_) => known(v),
    }
}

/// A value as text in a message or a key.
fn say(v: &V) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

/// The length of a list or a text, as the comparisons take numbers.
fn size(v: &V) -> f64 {
    let size = match v {
        V::Array(rows) => rows.len(),
        V::String(words) => words.encode_utf16().count(),
        V::Null | V::Bool(_) | V::Number(_) | V::Object(_) => panic!("{v} has no length"),
    };
    size as f64
}

fn number(words: &V) -> f64 {
    let words = word(words);
    words.parse().unwrap_or_else(|e| panic!("{words}: {e}"))
}

/// The text has these words first.
#[track_caller]
fn begins(text: &V, words: &str) {
    let text = say(text);
    assert!(
        text.starts_with(words),
        "{text} does not begin with {words}"
    );
}

/// The value, or another one where it is missing.
fn or<'a>(v: &'a V, other: &'a V) -> &'a V {
    if known(v) { v } else { other }
}

/// Changes each member. A list that is missing stays so.
fn each_of(rows: &V, change: impl FnMut(&V) -> V) -> V {
    if !known(rows) {
        return V::Null;
    }
    list(rows).iter().map(change).collect()
}

fn keep(rows: &V, wanted: impl Fn(&V) -> bool) -> V {
    let rows = list(rows).iter();
    rows.filter(|v| wanted(v)).cloned().collect()
}

fn find(rows: &V, wanted: impl Fn(&V) -> bool) -> V {
    let mut rows = list(rows).iter();
    rows.find(|v| wanted(v)).cloned().unwrap_or(V::Null)
}

fn find_last(rows: &V, wanted: impl Fn(&V) -> bool) -> V {
    let mut rows = list(rows).iter().rev();
    rows.find(|v| wanted(v)).cloned().unwrap_or(V::Null)
}

fn from_end(rows: &V, back: usize) -> V {
    let rows = list(rows);
    let at = rows.len().checked_sub(back);
    at.map_or(V::Null, |at| rows[at].clone())
}

/// One level of nested lists becomes one list.
fn flat(rows: &V) -> V {
    let rows = list(rows).iter();
    rows.flat_map(|v| match v {
        V::Array(rows) => rows.clone(),
        V::Null | V::Bool(_) | V::Number(_) | V::String(_) | V::Object(_) => vec![v.clone()],
    })
    .collect()
}

fn cat(parts: &[V]) -> V {
    parts.iter().flat_map(list).cloned().collect()
}

/// A part of a list or of a text. Negative places count from the end.
fn slice(rows: &V, from: isize, to: Option<isize>) -> V {
    if let V::String(words) = rows {
        let letters = words.chars().map(|c| json!(c)).collect::<V>();
        return json!(joined_by(&slice(&letters, from, to), ""));
    }
    let rows = list(rows);
    let place = |at: isize| {
        let at = if at < 0 {
            rows.len().saturating_sub(at.unsigned_abs())
        } else {
            at.unsigned_abs()
        };
        at.min(rows.len())
    };
    let (from, to) = (place(from), to.map_or(rows.len(), place));
    json!(rows[from..to.max(from)])
}

/// The sign as JavaScript has it: that of 0 is 0.
fn sign(value: f64) -> f64 {
    if value == 0. { 0. } else { value.signum() }
}

fn sorted(rows: &V) -> V {
    let mut rows: Vec<_> = list(rows).iter().map(say).collect();
    rows.sort();
    json!(rows)
}

/// A list has this member, or a text these words.
fn holds(rows: &V, wanted: impl Js) -> bool {
    let wanted = json!(wanted);
    if let V::String(words) = rows {
        return words.contains(word(&wanted));
    }
    list(rows).iter().any(|v| equal(v, &wanted))
}

fn joined_by(rows: &V, between: &str) -> String {
    let rows: Vec<_> = list(rows).iter().map(say).collect();
    rows.join(between)
}

fn split(words: &V, at: &str) -> V {
    word(words).split(at).collect()
}

fn pairs(fields: &V) -> V {
    let rows = fields.as_object().into_iter().flatten();
    rows.map(|(name, value)| json!([name, value])).collect()
}

fn keys(fields: &V) -> V {
    let rows = fields.as_object().into_iter().flatten();
    rows.map(|(name, _)| name.as_str()).collect()
}

fn values(fields: &V) -> V {
    let rows = fields.as_object().into_iter().flatten();
    rows.map(|(_, value)| value.clone()).collect()
}

fn object(rows: &V) -> V {
    let rows = list(rows).iter();
    let rows = rows.map(|row| (say(&row[0]), row[1].clone()));
    rows.collect::<Map<_, _>>().into()
}

fn without(fields: &V, names: &[&str]) -> V {
    let rows = fields.as_object().into_iter().flatten();
    let rows = rows.filter(|(name, _)| !names.contains(&name.as_str()));
    let rows = rows.map(|(name, value)| (name.clone(), value.clone()));
    rows.collect::<Map<_, _>>().into()
}

fn parsed(words: &V) -> V {
    serde_json::from_str(word(words)).unwrap_or_else(|e| panic!("{words}: {e}"))
}

fn maximum(rows: &V) -> f64 {
    list(rows).iter().map(num).fold(f64::NEG_INFINITY, f64::max)
}

fn minimum(rows: &V) -> f64 {
    list(rows).iter().map(num).fold(f64::INFINITY, f64::min)
}

fn control_tree(root: impl Js) -> V {
    call("emptyControl", json!([root]))
}

/// The views of an Android layout file.
fn android_layout(file: impl Js, xml: impl Js, options: impl Js) -> V {
    call("androidLayout", json!([file, xml, options]))
}

/// The point that a list of transforms moves another one to.
fn point_at(operations: impl Js, point: impl Js, area: impl Js) -> V {
    let name = "scripts/platforms/play-motion.mts#pointAt";
    call(name, json!([operations, point, area]))
}

fn convert_case(input: V) -> V {
    call("convertCase", json!([input]))
}

fn convert_element(facts: impl Js) -> V {
    call("convertElement", json!([facts]))
}

/// A conversion with options, or one in the theme of a platform's SDK.
fn convert_with(facts: impl Js, options: impl Js) -> V {
    call("convertElement", json!([facts, undef(), options]))
}

fn convert_in_theme(facts: impl Js, platform: &str, theme: &str) -> V {
    let make = json!({"$export": "adapters/native-map/inputs.mts#sdkTheme"});
    let convert = json!({"$export": "adapters/native-map/offline-styles.mts#convertElement"});
    let options = json!({"values": {"$ref": "theme"}});
    let replies = batch(vec![
        json!(["$call", ["theme", make, [platform, theme]]]),
        json!(["$call", [null, convert, [facts, undef(), options]]]),
    ]);
    assert!(!known(&replies[1]["error"]), "{}", replies[1]);
    replies[1]["value"].clone()
}

/// A table that the host exports as a map, as its entries.
fn entries_of(export: &str) -> V {
    let table = json!({"$export": format!("adapters/native-map/{export}")});
    batch(vec![json!(["$show", [table]])]).remove(0)
}

fn convert_native_styles(facts: impl Js) -> V {
    let name = "adapters/native-map/style-facts.mts#convertNativeStyles";
    call(name, json!([facts]))
}

/// The closed parts of an outline, each with its start.
fn subpaths(segments: impl Js) -> V {
    let name = "adapters/native-map/drawing.mts#subpaths";
    call(name, json!([segments]))
}

fn flatten_segments(segments: impl Js, tolerance: impl Js) -> V {
    let name = "adapters/native-map/drawing.mts#flattenSegments";
    call(name, json!([segments, tolerance]))
}

/// The hash of a file, as the records name it.
fn sha256_of(path: &str) -> String {
    let bytes = std::fs::read(root().join(path)).expect("a recorded file");
    format!("{:x}", Sha256::digest(bytes))
}

/// The rows once each, for a list that must not repeat one.
fn distinct(rows: &V) -> f64 {
    let rows = list(rows).iter().map(V::to_string);
    rows.collect::<BTreeSet<_>>().len() as f64
}

/// A script function with these arguments.
fn script(export: &str, args: V) -> V {
    call(&format!("scripts/platforms/{export}"), args)
}

/// A script function in the same steps as the ones that its arguments refer to. A file goes
/// as its text, since a generator may write its rows in the order of the keys.
fn steps_of(steps: &[(&str, &str, V)]) -> V {
    let steps = steps.iter().map(|(held, export, args)| {
        let export = json!({"$export": format!("scripts/platforms/{export}")});
        json!(["$call", [held, export, args]])
    });
    let mut last = batch(steps.collect()).pop().expect("a step");
    assert!(!known(&last["error"]), "{last}");
    last["value"].take()
}
fn file_of(path: &str) -> V {
    json!({"$json": crate::android_proofs::text(path)})
}

fn converted_tree(root: impl Js) -> V {
    call("convertedTree", json!([root]))
}

fn convert_motion(facts: impl Js, options: impl Js) -> V {
    let name = "scripts/platforms/convert-motion.mts#convertMotion";
    call(name, json!([facts, options]))
}

fn native_motion(facts: impl Js, options: impl Js) -> V {
    motion_fact("nativeMotion", json!([facts, options]))
}

fn motion_fact(name: &str, args: V) -> V {
    call(
        &format!("adapters/native-map/motion-facts.mts#{name}"),
        args,
    )
}

fn between(track: impl Js, timing: impl Js, time: impl Js) -> V {
    let name = "scripts/platforms/play-motion.mts#between";
    call(name, json!([track, timing, time]))
}

fn progress_at(animation: impl Js, time: impl Js) -> f64 {
    let name = "scripts/platforms/play-motion.mts#progressAt";
    num(&call(name, json!([animation, time])))
}

fn shown_at(animations: impl Js, time: impl Js, area: impl Js) -> V {
    let name = "scripts/platforms/play-motion.mts#shownAt";
    call(name, json!([animations, time, area]))
}

/// One batch of a script function, with the values its calls share held in the host.
fn replayed(export: &str, held: &[&V], calls: impl IntoIterator<Item = V>) -> Vec<V> {
    let play = json!({"$export": format!("platforms/{export}")});
    let held = held.iter().enumerate();
    let mut steps: Vec<_> = held
        .map(|(index, value)| json!(["$let", [format!("held{index}"), value]]))
        .collect();
    let skipped = steps.len();
    steps.extend(
        calls
            .into_iter()
            .map(|args| json!(["$call", [null, play, args]])),
    );
    let replies = batch(steps).into_iter().skip(skipped);
    let values = replies.map(|mut reply| {
        assert!(!known(&reply["error"]), "{export}: {reply}");
        reply["value"].take()
    });
    values.collect()
}

/// What a function gives for one animation at several times.
fn played(export: &str, animation: &V, times: impl IntoIterator<Item = f64>) -> Vec<V> {
    let calls = times
        .into_iter()
        .map(|time| json!([{"$ref": "held0"}, time]));
    replayed(export, &[animation], calls)
}

/// The farthest that an animation is from the recorded shares of its way, where
/// the host began it up to `last` milliseconds late, in the best quarter of one.
/// Times before `least` count as that one.
fn farthest_at_best(animation: &V, at: &V, last: u32, least: f64) -> f64 {
    let at: Vec<_> = list(at)
        .iter()
        .map(|row| (num(&row[0]), num(&row[1])))
        .collect();
    let lates = (0..=last * 4).map(|step| f64::from(step) / 4.);
    let times = lates.flat_map(|late| at.iter().map(move |(time, _)| (time - late).max(least)));
    let shown = played("play-motion.progressAt", animation, times);
    let farthest = shown.chunks(at.len()).map(|shown| {
        let gaps = shown
            .iter()
            .zip(&at)
            .map(|(shown, at)| (num(shown) - at.1).abs());
        gaps.fold(0., f64::max)
    });
    farthest.fold(f64::INFINITY, f64::min)
}

/// How a node looks at several times.
fn looks(animations: &V, area: &V, times: impl IntoIterator<Item = f64>) -> Vec<V> {
    let calls = times
        .into_iter()
        .map(|time| json!([{"$ref": "held0"}, time, {"$ref": "held1"}]));
    replayed("play-motion.shownAt", &[animations, area], calls)
}

/// The smallest miss of a movement that begins up to `most` milliseconds late, by quarters of
/// one. The search ends at the first misses that are small enough.
fn nearest(most: u32, enough: f64, misses: impl Fn(&[f64]) -> Vec<f64>) -> f64 {
    let lates: Vec<_> = (0..=most * 4).map(|step| f64::from(step) / 4.).collect();
    let mut best = f64::INFINITY;
    for lates in lates.chunks(16) {
        best = misses(lates).into_iter().fold(best, f64::min);
        if best < enough {
            break;
        }
    }
    best
}

/// The farthest that a movement is from the seen pairs of a second and a value, for each time
/// that it begins late.
fn misses(seen: &V, lates: &[f64], shown: impl Fn(Vec<f64>) -> Vec<f64>) -> Vec<f64> {
    let seen: Vec<_> = list(seen)
        .iter()
        .map(|row| (num(&row[0]) * 1000., num(&row[1])))
        .collect();
    let times = lates.iter();
    let times = times.flat_map(|late| seen.iter().map(move |(time, _)| (time - late).max(0.)));
    let shown = shown(times.collect());
    let farthest = shown.chunks(seen.len()).map(|shown| {
        let gaps = shown.iter().zip(&seen);
        gaps.map(|(shown, (_, seen))| (shown - seen).abs())
            .fold(0., f64::max)
    });
    farthest.collect()
}

/// The value of a track at a time, by what `read` finds in a keyframe.
fn along(track: &V, timing: &V, time: f64, read: impl Fn(&V) -> f64) -> f64 {
    let at = between(track, timing, time);
    let [one, other] = [0, 1].map(|end| read(&at[end]["value"]));
    one + (other - one) * num(&at[2])
}

/// The first track of a node for a property and its part, beside its timing.
fn track_of<'a>(
    animations: &'a V,
    node: &str,
    property: &str,
    part: Option<&str>,
) -> Option<(&'a V, &'a V)> {
    let own = list(animations).iter().filter(|one| one["target"] == node);
    let mut own = own.filter(|one| known(&one["timing"]));
    own.find_map(|one| {
        let mut tracks = list(&one["tracks"]).iter();
        let track =
            tracks.find(|track| track["property"] == property && track["part"].as_str() == part)?;
        Some((track, &one["timing"]))
    })
}

fn body_places(fact: impl Js, steps: impl Js) -> V {
    motion_fact("bodyPlaces", json!([fact, steps]))
}

mod appkit;
mod apple;
mod apple_filters;
mod apple_fonts;
mod apple_images;
mod apple_outlines;
mod apple_sizes;
mod apple_views;
mod auto_layout;
mod auto_layout_tree;
mod bodies;
mod content;
mod controls;
mod convert;
mod core_image;
mod direction;
mod flying_bars;
mod glass;
mod glass_joins;
mod glyphs;
mod gtk_motion;
mod hidden_text;
mod interrupted;
mod layer_cuts;
mod layer_shadows;
mod layers;
mod motion;
mod open_apple;
mod open_rows;
mod phases;
mod places;
mod polygon_shape;
mod relative_layout;
mod routes;
mod running;
mod shader_calls;
mod shader_run;
mod sheets;
mod simulator;
mod started;
mod symbol_configurations;
mod symbol_looks;
mod symbols;
mod tile_fade;
mod transform_order;
mod uikit_phone_limits;
mod vibrancy;
mod widgets;
mod zooms;
