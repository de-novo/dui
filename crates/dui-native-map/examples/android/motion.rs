//! What the framework's own classes did on the Android host (android-motion.mjs). These are the
//! facts that its reference does not state, or that differ from the constants it publishes.
use super::*;
use std::f64::consts::{E, PI};

pub(super) fn takes() -> V {
    read("fixtures/native-motion/android.json")["takes"].take()
}

pub(super) fn from() -> V {
    json!({
        "syntax": "attribute", "text": "sample",
        "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}
    })
}

/// Converts one Android fact for a target.
pub(super) fn convert(fact: V, target: &str) -> V {
    let base = json!({"from": from(), "platform": "Android"});
    call(
        "scripts/platforms/convert-motion.mts#convertMotion",
        json!([[with(base, fact)], {"target": target}]),
    )
}

/// What a box of a size shows at each time, by the shipped sampler.
pub(super) fn shown_at(animations: &V, times: &[f64], width: &V, height: &V) -> Vec<V> {
    let name = "scripts/platforms/window-values.mts#windowAt";
    let at = |time| json!([name, [animations, time, {"width": width, "height": height}]]);
    batch(times.iter().map(at).collect())
}

pub(super) fn column(take: &V, name: &str) -> usize {
    let at = list(&take["columns"]).iter().position(|c| c == name);
    at.unwrap_or_else(|| panic!("no column {name}"))
}

pub(super) fn half_cosine(share: f64) -> f64 {
    (1.0 - (PI * share.clamp(0.0, 1.0)).cos()) / 2.0
}

fn decelerate(share: f64) -> f64 {
    1.0 - (1.0 - share).powi(2)
}

fn share(time: f64, start: f64, length: f64) -> f64 {
    ((time - start) / length).clamp(0.0, 1.0)
}

fn any(_: &[f64]) -> bool {
    true
}

fn frames(take: &V) -> Vec<Vec<f64>> {
    let rows = list(&take["frames"]).iter();
    assert!(rows.len() > 0, "no frames");
    rows.map(|row| list(row).iter().map(num).collect())
        .collect()
}

/// The time and the value of a column in the frames that `rows` takes.
fn series(take: &V, name: &str, rows: impl Fn(&[f64]) -> bool) -> Vec<(f64, f64)> {
    let at = column(take, name);
    assert!(at > 0, "{name}");
    let frames = frames(take);
    let kept = frames.iter().filter(|row| rows(row));
    kept.map(|row| (row[0], row[at])).collect()
}

/// Every frame of a column is `expected(time)`, to within `tolerance`.
fn follows(
    take: &V,
    name: &str,
    expected: impl Fn(f64) -> f64,
    tolerance: f64,
    rows: impl Fn(&[f64]) -> bool,
) {
    for (time, value) in series(take, name, rows) {
        near(
            value,
            expected(time),
            tolerance,
            &format!("{name} at {time}"),
        );
    }
}

/// Every frame of a column is what a converted animation gives. `clock` turns
/// the time of the frame into the time of the animation, and `value` its
/// progress into the measured value.
fn runs(
    take: &V,
    name: &str,
    animation: &V,
    clock: impl Fn(f64) -> f64,
    value: impl Fn(f64, f64) -> f64,
    tolerance: f64,
    rows: impl Fn(&[f64]) -> bool,
) {
    let series = series(take, name, rows);
    let progress = "scripts/platforms/play-motion.mts#progressAt";
    let calls = series.iter();
    let calls = calls.map(|(time, _)| json!([progress, [animation, clock(*time)]]));
    let progress = batch(calls.collect());
    for ((time, measured), progress) in series.iter().zip(&progress) {
        let expected = value(*time, num(progress));
        near(*measured, expected, tolerance, &format!("{name} at {time}"));
    }
}

#[test]
fn the_clock_of_the_host_keeps_the_wait_of_an_animator() {
    let expected = |time| half_cosine(share(time, 320.0, 300.0));
    let take = &takes()["animator-startDelay"];
    follows(take, "translateX", expected, 0.001, any);
}

#[test]
fn animate_layout_changes_fades_and_moves_at_once_without_the_waits_its_class_has() {
    // The view fades from the first frame on, not after 300 ms, and the next one moves meanwhile.
    let takes = takes();
    let enter = &takes["animateLayoutChanges-enter"];
    let exit = &takes["animateLayoutChanges-exit"];
    let fade = |time| half_cosine(share(time, 20.0, 300.0));
    let moved = |time| 20.0 * decelerate(share(time, 43.0, 300.0));
    follows(enter, "alpha", fade, 0.001, any);
    follows(
        exit,
        "alpha",
        |time| 1.0 - fade(time),
        0.001,
        |row| row[0] < 320.0,
    );
    follows(enter, "nextTop", moved, 0.5, any);
    follows(exit, "nextTop", |time| 20.0 - moved(time), 0.5, any);
}

#[test]
fn the_bar_of_a_scroller_stays_longer_when_the_scroll_has_to_show_it_first() {
    let takes = takes();
    // The Material themes wait for 400 ms, the older ones for 300.
    for (name, wait) in [("scrollbar", 750.0), ("scrollbar-again", 400.0)] {
        let fade = |time| 1.0 - share(time, wait, 250.0);
        let shown = |row: &[f64]| row[1] > 0.0 && row[0] > 0.0;
        follows(&takes[name], "alpha", fade, 0.005, shown);
    }
}

#[test]
fn change_bounds_moves_only_its_targets_and_their_content_is_laid_out_once() {
    let takes = takes();
    // The view grows from 20 to 60; the one under it is at its last place from the first frame on.
    let targets = frames(&takes["changeBounds-target"]);
    assert!(targets[1..].iter().all(|row| row[6] == 60.0));
    let eased = |time| half_cosine(share(time, 40.0, 300.0));
    let next = |time| 20.0 + 40.0 * eased(time);
    follows(&takes["changeBounds"], "nextTop", next, 0.5, any);
    for name in ["changeBounds-text", "changeBounds-text-resizeClip"] {
        let take = &takes[name];
        let [lines, width, scale] = ["lines", "textWidth", "scale"].map(|c| column(take, c));
        for row in &frames(take)[1..] {
            assert_eq!(
                [row[lines], row[width], row[scale]],
                [3.0, 40.0, 1.0],
                "{name}"
            );
        }
    }
    // With `resizeClip` the view keeps the larger size and is cut.
    let take = &takes["changeBounds-text-resizeClip"];
    let running = |row: &[f64]| row[0] > 0.0 && row[0] < 340.0;
    follows(take, "width", |_| 100.0, 0.0, running);
    follows(
        take,
        "clip",
        |time| 100.0 - 60.0 * eased(time),
        0.6,
        running,
    );
}

const ENDLESS: [&str; 2] = ["indeterminate-repeat", "indeterminate-cycle-1000"];

/// The level shown is one frame of a hundredth of a second behind at most, once per round.
fn between_turns(length: f64) -> impl Fn(&[f64]) -> bool {
    move |row| {
        let turn = row[0] / length % 1.0;
        row[0] > 0.0 && turn > 0.04 && turn < 0.96
    }
}

/// Whether a round that goes there and back is on its way back.
fn back(time: f64, length: f64) -> bool {
    (time / length).floor() % 2.0 == 1.0
}

#[test]
fn an_endless_progress_bar_runs_its_level_at_one_speed() {
    let takes = takes();
    for name in ENDLESS {
        let given = &takes[name]["given"];
        let length = num(&given["indeterminateDuration"]);
        let cycle = given["indeterminateBehavior"] == "cycle";
        let wave = |time| {
            let part = time / length % 1.0;
            if cycle && back(time, length) {
                1.0 - part
            } else {
                part
            }
        };
        follows(&takes[name], "level", wave, 0.03, between_turns(length));
    }
}

#[test]
fn a_marquee_rests_after_a_run_not_before_it() {
    let takes = takes();
    let take = &takes["marquee-1"];
    let given = &take["given"];
    let way = num(&given["content"]) + num(&given["container"]) / 3.0;
    let run = way / 30.0 * 1000.0;
    let scroll = |time: f64| ((time - 10.0).max(0.0) * 0.03).min(way);
    follows(take, "scroll", scroll, 0.4, |row| row[3] == 1.0);
    let frames = frames(take);
    let last = frames.iter().rfind(|row| row[3] == 1.0).expect("a run");
    near(last[0], run + 1200.0, 200.0, "the last frame of the run");
}

#[test]
fn the_pictures_show_the_stretch_and_the_glow_of_a_pulled_edge() {
    let takes = takes();
    let strength = |distance: f64| 0.016 * (distance + 1.0 - (-distance * E / 0.33).exp());
    for (pulled, distance) in [("0.1", 0.1), ("0.5", 0.5), ("1.0", 1.0)] {
        let take = &takes[format!("stretch-picture-{pulled}")];
        let height = num(&take["given"]["container"][1]);
        let s = strength(distance);
        for row in frames(take) {
            let [content, shown] = [row[0], row[1]];
            let rest = 1.0 - shown / height;
            let from = height * (1.0 / (1.0 + s) - rest / (1.0 + s * (0.3 + 0.7 * rest)));
            assert!(
                (from - content).abs() < 0.3,
                "{pulled}: {shown} shows {from}, not {content}"
            );
        }
    }
    for pulled in ["0.1", "0.5"] {
        let take = &takes[format!("glow-picture-{pulled}")];
        let given = &take["given"];
        let width = num(&given["container"][0]);
        let scale = num(&given["scale"]);
        let radius = 1.2 * width;
        for row in frames(take) {
            let [across, depth] = [row[0], row[1]];
            let chord = (radius.powi(2) - (across - width / 2.0).powi(2)).sqrt();
            let slice = (chord - 3f64.sqrt() / 2.0 * radius) * scale;
            assert!(
                (slice - depth).abs() < 0.3,
                "{pulled}: {depth} deep at {across}, not {slice}"
            );
        }
        assert!((num(&given["light"]) - num(&given["alpha"])).abs() < 0.003);
    }
}

#[test]
fn only_the_item_of_a_spinner_is_narrowed_by_its_own_width_in_pixels() {
    let takes = takes();
    for row in frames(&takes["narrowed-spinner"]) {
        let [text, scale] = [row[0], row[2]];
        let width = text.ceil();
        let over = (text + 1.0 - width) / width;
        let narrowed = over > 0.0 && over <= 0.07;
        let expected = if narrowed { 1.0 - over - 0.005 } else { 1.0 };
        near(scale, expected, 0.001, &format!("{text}"));
    }
    assert!(
        frames(&takes["narrowed-view"])
            .iter()
            .all(|row| row[2] == 1.0)
    );
}

#[test]
fn what_the_converter_writes_runs_like_the_framework() {
    let takes = takes();
    let converted = |kind: &str, more: V| {
        let fact = with(json!({"motion": "widget", "type": kind}), more);
        let mut made = convert(fact, "card");
        same!(made["unresolved"], []);
        made["animations"].take()
    };
    // The host starts a fade with its first frame, and a move with the frame after that.
    let changes = converted("animateLayoutChanges", json!({}));
    let [enter, exit, moved] = [0, 1, 2].map(|i| &changes[i]);
    let after = |start: f64| move |time: f64| time - start;
    let coming = &takes["animateLayoutChanges-enter"];
    let going = &takes["animateLayoutChanges-exit"];
    runs(coming, "alpha", enter, after(20.0), |_, p| p, 0.001, any);
    let until = |row: &[f64]| row[0] < 320.0;
    runs(
        going,
        "alpha",
        exit,
        after(20.0),
        |_, p| 1.0 - p,
        0.001,
        until,
    );
    runs(
        coming,
        "nextTop",
        moved,
        after(43.0),
        |_, p| 20.0 * p,
        0.5,
        any,
    );
    runs(
        going,
        "nextTop",
        moved,
        after(43.0),
        |_, p| 20.0 - 20.0 * p,
        0.5,
        any,
    );

    for (name, is_shown) in [("scrollbar", undef()), ("scrollbar-again", json!(true))] {
        let given = json!({"scrollbarThumbVertical": "#123456"});
        let bar = converted(
            "scrollbars",
            json!({"arguments": given, "isShown": is_shown}),
        );
        let shown = |row: &[f64]| row[1] > 0.0 && row[0] > 0.0;
        runs(
            &takes[name],
            "alpha",
            &bar[0],
            |t| t,
            |_, p| 1.0 - p,
            0.005,
            shown,
        );
    }

    for name in ENDLESS {
        let given = json!({"gravity": "left", "clipOrientation": "horizontal"});
        let picture = json!({"type": "clip", "arguments": given});
        let more = json!({"arguments": takes[name]["given"], "picture": picture});
        let bar = converted("indeterminate", more);
        let timing = &bar[0]["timing"];
        assert_eq!(timing["iterations"], "infinite");
        let length = num(&timing["durationMs"]);
        let alternate = timing["direction"] == "alternate";
        let level = |time, p| {
            if alternate && back(time, length) {
                1.0 - p
            } else {
                p
            }
        };
        let round = |time| time % length;
        runs(
            &takes[name],
            "level",
            &bar[0],
            round,
            level,
            0.03,
            between_turns(length),
        );
    }
}

// Reuse this suite's synchronous converter process across platform comparisons.
#[path = "motion_samples.rs"]
mod samples;
