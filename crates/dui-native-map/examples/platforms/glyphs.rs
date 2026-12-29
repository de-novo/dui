//! The converted glyphs of a changing text against what SwiftUI shows in the motion hosts.
use super::*;

fn rows() -> &'static V {
    &read("fixtures/native-motion/swiftui-texts.json")["rows"]
}
fn from() -> V {
    json!({"syntax": "modifier", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
/// The blocks that have a color in the host, in the order of the fixture.
fn blocks() -> V {
    json!(["▆", "▇", "█"])
}
/// Text at rest keeps to the pixels, and a picture has 255 steps of a color: in points, and as a
/// * share of the ink.
const PLACE: f64 = 0.65;
const SPREAD: f64 = 0.45;
const INK: f64 = 0.05;
/// What a glyph shows of its color, in points², when the rounding takes most of its blurred edges.
const FAINT: f64 = 20.;
fn converted(given2: impl Js, more: impl Js) -> V {
    let given2 = json!(given2);
    let numbers = or(&given2["numbers"], &json!([])).clone();
    let more = json!(more);
    let call = (if truthy(&json!(size(&numbers))) {
        with(
            given2["transition"].clone(),
            json!({"arguments": {"value": numbers[1]}}),
        )
    } else {
        given2["transition"].clone()
    });
    let fact = with(
        json!({"from": from(), "platform": "iOS", "motion": "transition", "transition": call, "spec": {"type": "linear", "arguments": {"duration": num(&given2["duration"]) / 1000.}}, "glyphs": with(given2["glyphs"].clone(), json!({"previousValue": sent(&numbers[0])}))}),
        more.clone(),
    );
    convert_motion(json!([fact]), json!({"target": "text"}))
}
/// The value of a property of `node` at a time, or `rest` where none is under way.
fn value_of(
    (animations, node, time): (&V, &str, f64),
    (property, part): (&str, Option<&str>),
    read: impl Fn(&V) -> f64,
    rest: f64,
) -> f64 {
    let Some((track, timing)) = track_of(animations, node, property, part) else {
        return rest;
    };
    let delay = timing["delayMs"].as_f64().unwrap_or(0.);
    along(track, timing, (time - delay).max(0.), read)
}
fn style_of(part: &V, name: &str) -> f64 {
    let style = find(&part["style"], |row| row["property"] == name);
    num(&style["value"]["value"])
}
/// A glyph as drawn: how much of a color it has, its middle and its spread.
struct Drawn {
    sum: f64,
    x: f64,
    y: f64,
    across: f64,
    down: f64,
}
/// One glyph as drawn at a time.
fn drawn(animations: &V, part: &V, ink: &V, time: f64) -> Drawn {
    let at = (animations, word(&part["id"]), time);
    let moved = |axis: &str| {
        let read = |v: &V| num(&v["operations"][0]["translate"][axis]["value"]);
        value_of(at, ("transform", Some("translate")), read, 0.)
    };
    let scale = |v: &V| num(&v["operations"][0]["scale"]["x"]);
    let scale = value_of(at, ("transform", Some("scale")), scale, 1.);
    let blur = |v: &V| num(&v["operations"][0]["radius"]["value"]);
    let blur = value_of(at, ("filter", None), blur, 0.);
    let opacity = value_of(at, ("opacity", None), |v| num(&v["value"]), 1.);
    let (width, height) = (num(&ink["width"]), num(&ink["height"]));
    let spread = |side: f64| scale * (side / 12_f64.sqrt()).hypot(blur);
    Drawn {
        sum: opacity * scale.powi(2) * width * height,
        x: style_of(part, "left") + style_of(part, "transformOriginX") + moved("x"),
        y: style_of(part, "top") + style_of(part, "transformOriginY") + moved("y"),
        across: spread(width),
        down: spread(height),
    }
}
fn still(ink: &V) -> Drawn {
    let (width, height) = (num(&ink["width"]), num(&ink["height"]));
    Drawn {
        sum: width * height,
        x: num(&ink["x"]) + width / 2.,
        y: num(&ink["y"]) + height / 2.,
        across: width / 12_f64.sqrt(),
        down: height / 12_f64.sqrt(),
    }
}
/// What a color shows of several glyphs together.
fn together(all: &[Drawn]) -> [f64; 5] {
    let sum = all.iter().map(|one| one.sum).sum::<f64>();
    let mean =
        |read: &dyn Fn(&Drawn) -> f64| all.iter().map(|one| one.sum * read(one)).sum::<f64>() / sum;
    let (x, y) = (mean(&|one| one.x), mean(&|one| one.y));
    [
        sum,
        x,
        y,
        mean(&|one| one.across.powi(2) + (one.x - x).powi(2)).sqrt(),
        mean(&|one| one.down.powi(2) + (one.y - y).powi(2)).sqrt(),
    ]
}
fn shown_at(result: &V, glyphs: &V, block: &V, time: f64) -> Vec<Drawn> {
    let animations = &result["animations"];
    let hiding = find(animations, |one| one["target"] == "text");
    let is_block = |one: &&V| one["text"] == *block;
    if !known(&hiding) || time > num(&hiding["timing"]["durationMs"]) {
        let after = list(&glyphs["after"]).iter().filter(is_block);
        return after.map(|one| still(&one["ink"])).collect();
    }
    let parts = list(&result["parts"]).iter().filter(is_block);
    let shown = parts.map(|part| {
        let is_old = word(&part["id"]).contains("/glyph-old");
        let glyphs = &glyphs[if is_old { "before" } else { "after" }];
        let left = style_of(part, "left");
        let own = find(glyphs, |one| is_block(&one) && num(&one["x"]) == left);
        drawn(animations, part, &own["ink"], time)
    });
    shown.collect()
}
/// Whether a color that the host shows is where the converted glyphs are.
fn compare(what: &str, all: &[Drawn], expected: &V, full: f64) {
    let seen = expected[0].as_f64().unwrap_or(0.);
    if seen < FAINT {
        let area = all.iter().map(|one| one.sum).fold(0., f64::max);
        assert!(area < FAINT, "{what}: {area}, not {seen}");
        return;
    }
    let found = together(all);
    let blurred = if seen < INK * full { 2. } else { 1. };
    let least = [INK * full, PLACE, PLACE, SPREAD * blurred, SPREAD * blurred];
    for (side, value) in found.iter().enumerate() {
        assert!(
            (value - num(&expected[side])).abs() <= least[side],
            "{what}: {found:?}, not {expected}"
        );
    }
}
fn largest(glyphs: &V, block: &V) -> f64 {
    let all = list(&glyphs["before"]).iter().chain(list(&glyphs["after"]));
    let sizes = all
        .filter(|one| one["text"] == *block)
        .map(|one| num(&one["ink"]["width"]) * num(&one["ink"]["height"]));
    sizes.fold(f64::NEG_INFINITY, f64::max)
}
#[test]
fn each_glyph_of_a_text_comes_stays_and_goes_as_swiftui_shows_it() {
    for row in list(&rows()) {
        let result = converted(row, undef());
        check(&result["unresolved"], &json!([]), word(&row["name"]));
        for at in list(&row["at"]) {
            let time = num(&at[0]);
            for (index, block) in list(&blocks()).iter().enumerate() {
                if *block == row["covered"] {
                    continue;
                }
                let all = shown_at(&result, &row["glyphs"], block, time);
                let what = format!("{}, {block} at {time}", row["name"]);
                let full = largest(&row["glyphs"], block);
                compare(&what, &all, &at[index + 1], full);
            }
        }
    }
}

#[test]
fn a_glyph_lies_over_the_one_before_it_in_the_text() {
    let blocks = blocks();
    for row in list(&keep(&rows(), |one| truthy(&one["covered"]))) {
        let (name, covered) = (&row["name"], &row["covered"]);
        let result = converted(row, undef());
        let mut places = list(&blocks).iter();
        let place = places.position(|one| one == covered).expect("a block");
        let hidden = list(&row["at"]).iter().map(|at| {
            let shown = shown_at(&result, &row["glyphs"], covered, num(&at[0]));
            together(&shown)[0] - at[place + 1][0].as_f64().unwrap_or(0.)
        });
        let hidden = hidden.fold(f64::NEG_INFINITY, f64::max);
        assert!(hidden > INK * largest(&row["glyphs"], covered), "{name}");
        let seen = each_of(&result["parts"], |part| part["text"].clone());
        let seen = keep(&seen, |text| holds(&blocks, text));
        // One that is not there has the first glyph after it, as an index of -1 gives.
        let at = list(&seen).iter().position(|one| one == covered);
        let over = &seen[at.map_or(0, |at| at + 1)];
        assert!(
            truthy(over) && over != covered,
            "{name}: {covered} is the last of {seen}"
        );
    }
}

#[test]
fn a_changing_text_needs_its_glyphs_the_numbers_and_one_font() {
    let made30 = rows();
    let reason = |more: V, given: V| {
        let given = preset(given, &made30[0]);
        converted(&given, &more)["unresolved"][0]["reason"].clone()
    };
    let made31 = made30[0]["glyphs"]["after"].clone();
    says(
        &reason(json!({"glyphs": undef()}), undef()),
        &["glyphs of the text"],
    );
    says(
        &reason(
            json!({"glyphs": with(made30[0]["glyphs"].clone(), json!({"after": [with(made31[0].clone(), json!({"ink": undef()}))]}))}),
            undef(),
        ),
        &["ink of a glyph"],
    );
    says(
        &reason(json!({"spec": undef()}), undef()),
        &["animation of its own"],
    );
    says(
        &reason(
            json!({}),
            with(made30[0].clone(), json!({"numbers": [undef(), 2]})),
        ),
        &["number before or after"],
    );
    says(
        &reason(
            json!({"glyphs": {"before": [made31[0]], "after": [with(made31[0].clone(), json!({"ink": with(made31[0]["ink"].clone(), json!({"height": 20}))}))]}}),
            undef(),
        ),
        &["changes its font"],
    );
}

#[test]
fn a_text_that_does_not_change_does_not_move() {
    let made32 = rows();
    let row = without(&made32[0], &["glyphs"]);
    same!(converted(with(row.clone(), json!({"glyphs": {"before": made32[0]["glyphs"]["after"], "after": made32[0]["glyphs"]["after"]}})), undef()), {"animations": [], "parts": [], "unresolved": []});
}
