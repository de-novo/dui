//! Views of SwiftUI that go through phases, against what it shows: scripts/platforms/uikit-motion.mjs
//! records these in fixtures/native-motion/swiftui-phases.json and swiftui-followed.json.
use super::*;

fn recorded(name: &str) -> &'static V {
    &read(&format!("fixtures/native-motion/{name}.json"))["rows"]
}
fn from() -> V {
    json!({"syntax": "modifier", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn number_in(value: &V) -> f64 {
    num(if value["kind"] == "number" {
        &value["value"]
    } else {
        &value["operations"][0]["translate"]["x"]["value"]
    })
}
fn animations_of(fact: impl Js) -> V {
    let fact = json!(fact);
    let made = convert_motion(
        json!([with(
            json!({"from": from(), "platform": "iOS"}),
            fact.clone()
        )]),
        json!({"target": "card"}),
    );
    same!(made["unresolved"], []);
    made["animations"].clone()
}
/// What the animations give the value at each time: the last one that shows, or `rest`.
fn values_at(animations: &V, times: &[f64], rest: &V) -> Vec<f64> {
    let delay_of = |timing: &V| timing["delayMs"].as_f64().unwrap_or(0.);
    let showing = |time: f64| {
        list(animations).iter().rposition(|one| {
            let timing = &one["timing"];
            time >= delay_of(timing)
                && (timing["iterations"] == "infinite"
                    || time < delay_of(timing) + num(&timing["durationMs"]))
        })
    };
    let runs: Vec<_> = times.iter().map(|time| showing(*time)).collect();
    let calls = runs.iter().zip(times).filter_map(|(run, time)| {
        let run = (*run)?;
        let timing = &animations[run]["timing"];
        let duration = &timing["durationMs"];
        let track = json!({"$ref": ["held0", run, "tracks", 0]});
        let passed = (time - delay_of(timing)) % num(duration);
        Some(json!([track, {"durationMs": duration}, passed]))
    });
    let mut shown = replayed("play-motion.between", &[animations], calls).into_iter();
    let values = runs.iter().map(|run| {
        if run.is_none() {
            return num(rest);
        }
        let at = shown.next().expect("a shown value");
        let [one, other] = [0, 1].map(|end| number_in(&at[end]["value"]));
        one + (other - one) * num(&at[2])
    });
    values.collect()
}
/// How long a phase lasts in milliseconds, as a window on the screen showed it.
fn phase_length(spec: &V) -> f64 {
    if !known(spec) {
        return 0.;
    }
    let given = &spec["arguments"];
    match given["stiffness"].as_f64() {
        Some(stiffness) if stiffness != 0. => 2000. * PI / stiffness.sqrt(),
        Some(_) | None => given["duration"].as_f64().unwrap_or(0.5) * 1000.,
    }
}
/// One frame of the host, which begins an animation up to two of them late.
const FRAME: f64 = 1000. / 60.;
/// The step in which SwiftUI moves a spring. A frame shows the one before or after its time.
const STEP: f64 = 1000. / 300.;
#[test]
fn a_view_goes_on_to_its_next_phase_when_the_duration_of_the() {
    for row in list(&recorded("swiftui-phases")) {
        let fact = &row["facts"][0];
        let animations = animations_of(fact);
        let phases = &fact["phases"];
        let count = list(phases).len();
        let size = maximum(phases) - minimum(phases);
        let (begins, at) = (list(&row["begins"]), &row["at"]);
        let mut ideal = 0.;
        for (round, begin) in begins.iter().enumerate() {
            let begin = num(begin);
            let end = begins
                .get(round + 1)
                .map_or_else(|| num(&from_end(at, 1)[0]) + 1., num);
            let rows = keep(at, |row| num(&row[0]) > begin && num(&row[0]) < end);
            let length = phase_length(&fact["animations"][(round + 1) % count]);
            let within = |time: f64| {
                let is_last = truthy(&fact["once"]) && round == count - 1;
                let time = if is_last {
                    time
                } else {
                    time.min(length - 1e-6)
                };
                ideal + time.max(0.)
            };
            // Up to two frames late, in the step before, at or after each time.
            let rows = list(&rows);
            if rows.is_empty() {
                ideal += length;
                continue;
            }
            let mut times = Vec::new();
            for late in [0., 1., 2.] {
                for row in rows {
                    let time = num(&row[0]) - begin - late * FRAME;
                    times.extend([-STEP, 0., STEP].map(|step| within(time + step)));
                }
            }
            let shown = values_at(&animations, &times, &phases[0]);
            let best = shown.chunks(rows.len() * 3).map(|shown| {
                let gaps = shown.chunks(3).zip(rows).map(|(around, row)| {
                    let gaps = around.iter().map(|value| (value - num(&row[1])).abs());
                    gaps.fold(f64::INFINITY, f64::min)
                });
                gaps.fold(0., f64::max)
            });
            let best = best.fold(f64::INFINITY, f64::min);
            // A spring under a phase that begins late has gone on until then.
            assert!(
                best < 0.01 * size,
                "{}, phase {} at {begin} ms: {best}",
                row["name"],
                round + 1
            );
            ideal += length;
        }
    }
}

#[test]
fn a_spring_after_a_finger_begins_at_rest_whether_its_speed_was() {
    for row in list(&recorded("swiftui-followed")) {
        let (at, end) = (&row["at"], &row["end"]);
        let start = &at[0][1];
        let mut places = list(at).iter();
        let first = places
            .rposition(|row| equal(&row[1], start))
            .expect("start");
        let values = json!({"values": {"from": start, "to": end}});
        let run = animations_of(with(row["facts"][0].clone(), values))[0].clone();
        let after = &list(at)[first..];
        let (track, timing) = (&run["tracks"][0], &run["timing"]);
        let calls = after.iter().map(|row| {
            let time = num(&row[0]) - num(&at[first][0]);
            json!([{"$ref": "held0"}, {"$ref": "held1"}, time])
        });
        let found = replayed("play-motion.between", &[track, timing], calls);
        for (shown, at) in after.iter().zip(found) {
            let [one, other] = [0, 1].map(|end| number_in(&at[end]["value"]));
            let value = one + (other - one) * num(&at[2]);
            // SwiftUI moves the spring in steps, and the sampler here does not.
            assert!(
                (value - num(&shown[1])).abs() < 0.02 * (num(end) - num(start)).abs(),
                "{}, {} ms: {value}, not {}",
                row["name"],
                shown[0],
                shown[1]
            );
        }
    }
}

#[test]
fn phases_that_the_converter_cannot_follow_say_why() {
    let linear = json!({"type": "Animation.linear", "arguments": {"duration": 0.4}});
    let spring = json!({"type": "Animation.spring", "arguments": {"duration": 0.4}});
    fn reason_of(fact: impl Js) -> V {
        let fact = json!(fact);
        let made13 = convert_motion(
            json!([with(
                json!({"from": from(), "platform": "iOS", "motion": "phases", "input": "View.opacity", "phases": [0, 1]}),
                fact.clone()
            )]),
            json!({"target": "card"}),
        );
        same!(made13["animations"], []);
        made13["unresolved"][0]["reason"].clone()
    }
    says(
        &reason_of(
            json!({"animations": [{"type": "repeatForever", "arguments": {"animation": linear}}, linear]}),
        ),
        &["repeats without end"],
    );
    says(
        &reason_of(json!({"animations": [null, null]})),
        &["have no end"],
    );
    says(
        &reason_of(
            json!({"input": "View.foregroundStyle", "phases": ["#000000", "#ffffff"], "animations": [spring, spring]}),
        ),
        &["values that are numbers"],
    );
}
