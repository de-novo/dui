//! Writes the looks of GTK 4, rules/controls/*.v1.json, from what the GTK reference host recorded
//! in rules/controls/measured: `adwaita`, with libadwaita, and `gtk`, GTK's own theme.
//!
//!   cargo run -p dui-native-map --example gtk-looks -- adwaita            compare with the recorded table
//!   cargo run -p dui-native-map --example gtk-looks -- adwaita --write    write the table
//!   … -- gtk [--write]                                                    the same for GTK's own theme
//!
//! `controls [DIR]` compares what the host measured (default target/gtk-host and, for GTK's own
//! theme, target/gtk-default-host) with rules/controls/measured, and `styles [DIR]` its style cases
//! (default target/gtk-host/styles). `--write` records them. See scripts/platforms/gtk-host.
//!
//! `motion [DIR]` reads the `motion.json` that the host wrote (default target/gtk-host) and prints
//! the curves of GTK's animations; with `--write` it records them in measured/gtk-motion.v1.json.
use dui_native_map::foundation::fact::FactValue as F;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

#[path = "look/gtk/fit.rs"]
mod fit;
#[path = "look/flat.rs"]
mod flat;
#[path = "look/gtk/mod.rs"]
mod gtk;
#[path = "look/indented.rs"]
mod indented;
#[path = "look/lines.rs"]
mod lines;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "only the Apple looks compare colors in bytes")
)]
#[path = "look/measure.rs"]
mod measure;
#[path = "look/gtk/motion.rs"]
mod motion;
#[path = "look/gtk/pictures.rs"]
mod pictures;
#[path = "look/gtk/probes.rs"]
mod probes;
#[path = "look/gtk/record.rs"]
mod record;
use measure::{nearest, round};

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(message) => {
            println!("{}", message.trim_end());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn path(name: &str) -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "../../rules/controls"]
        .iter()
        .collect::<PathBuf>()
        .join(format!("{name}.v1.json"))
}
fn read(name: &str) -> Result<String, String> {
    fs::read_to_string(path(name)).map_err(|error| format!("{name}: {error}"))
}
fn parsed(name: &str) -> Result<F, String> {
    serde_json::from_str(&read(name)?).map_err(|error| format!("{name}: {error}"))
}
/// A folder of the host's, if the arguments name one, and whether to write.
fn folder<'a>(args: &'a [&'a str]) -> Result<(Option<&'a Path>, bool), String> {
    let (args, write) = match args {
        [args @ .., "--write"] | ["--write", args @ ..] => (args, true),
        args => (args, false),
    };
    match args {
        [] => Ok((None, write)),
        [folder] if !folder.starts_with("--") => Ok((Some(Path::new(folder)), write)),
        _ => Err(format!("unknown options: {}", args.join(" "))),
    }
}
fn target(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(folder)
}
fn record_motion(args: &[&str]) -> Result<String, String> {
    let (folder, write) = folder(args)?;
    let file = folder
        .map_or_else(|| target("gtk-host"), Path::to_owned)
        .join("motion.json");
    let seen = fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    let seen = serde_json::from_str(&seen).map_err(|error| format!("motion.json: {error}"))?;
    let made = motion::json(&motion::facts(&seen)?)?;
    if write {
        fs::write(path("measured/gtk-motion"), made).map_err(|error| error.to_string())?;
        return Ok("wrote rules/controls/measured/gtk-motion.v1.json".to_owned());
    }
    Ok(made)
}
fn record_cases(name: &str, cases: &F, write: bool) -> Result<String, String> {
    let made = indented::document(cases)?;
    let file = format!("measured/{name}");
    if write {
        fs::write(path(&file), made).map_err(|error| error.to_string())?;
        return Ok(format!("wrote {} cases", cases.at("cases").pairs().len()));
    }
    match made == read(&file)? {
        true => Ok(format!("{name} controls: same as recorded")),
        false => Err(format!("{name} controls: differ from the recorded file")),
    }
}
fn record_styles(args: &[&str]) -> Result<String, String> {
    let (folder, write) = folder(args)?;
    let folder = folder.map_or_else(|| target("gtk-host/styles"), Path::to_owned);
    record_cases("gtk-styles", &record::styles(&folder)?, write)
}
fn record_controls(args: &[&str]) -> Result<String, String> {
    let (folder, write) = folder(args)?;
    let mut folders: Vec<_> = folder.map(Path::to_owned).into_iter().collect();
    if folders.is_empty() {
        folders.extend(["gtk-host", "gtk-default-host"].map(target));
        folders.retain(|folder| folder.exists());
    }
    if folders.is_empty() {
        return Err(
            "target/gtk-host does not exist; run scripts/platforms/gtk-host first".to_owned(),
        );
    }
    let made = folders.iter().map(|folder| {
        let (name, cases) = record::controls(folder)?;
        record_cases(name, &cases, write)
    });
    // Each theme has its own word, also after one that differs.
    let made: Vec<_> = made.collect();
    let differs = made.iter().any(Result::is_err);
    let words = made
        .into_iter()
        .map(|made| made.unwrap_or_else(|error| error));
    let words = words.collect::<Vec<_>>().join("\n");
    if differs { Err(words) } else { Ok(words) }
}
fn run(args: &[&str]) -> Result<String, String> {
    let (look, table) = match args {
        ["motion", args @ ..] => return record_motion(args),
        ["controls", args @ ..] => return record_controls(args),
        ["styles", args @ ..] => return record_styles(args),
        ["adwaita", ..] => {
            let table = gtk::look::adwaita(&parsed("measured/gtk")?, &parsed("adwaita")?)?;
            ("adwaita", table)
        }
        ["gtk", ..] => ("gtk", gtk::look::gtk(&parsed("measured/gtk-default")?)?),
        _ => return Err("name a look, adwaita or gtk, or controls, styles or motion".to_owned()),
    };
    let made = lines::json(&table)? + "\n";
    match &args[1..] {
        ["--write"] => {
            fs::write(path(look), made).map_err(|error| error.to_string())?;
            Ok(format!("wrote rules/controls/{look}.v1.json"))
        }
        [] if made == read(look)? => Ok(format!("{look} look: same as generated")),
        [] => Err(format!("{look} look: differs from the measured file")),
        options => Err(format!("unknown options: {}", options.join(" "))),
    }
}

#[test]
fn the_recorded_looks_are_what_the_measured_files_give() {
    for look in ["adwaita", "gtk"] {
        assert_eq!(run(&[look]), Ok(format!("{look} look: same as generated")));
    }
    for wrong in [&["gtk", "--wrte"][..], &["motion", "--wrte"], &["kde"], &[]] {
        assert!(run(wrong).is_err(), "{wrong:?}");
    }
}
#[cfg(test)]
fn at<'a>(value: &'a mut F, path: &str) -> &'a mut F {
    path.split('/').fold(value, |value, key| match value {
        F::Record(fields) => {
            let found = fields.iter_mut().find(|(name, _)| name == key);
            &mut found.expect(path).1
        }
        F::List(items) => &mut items[key.parse::<usize>().expect(path)],
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => unreachable!("{path} ends early"),
    })
}
/// Each color of `gtk` is opaque and its boxes have an edge, unlike those of libadwaita.
#[test]
fn each_look_has_the_colors_and_sizes_of_its_theme() {
    let color = |color: &str| F::Text(color.to_owned());
    for (look, place, value) in [
        ("adwaita", "colors/view/light", color("#ffffff")),
        ("adwaita", "colors/view/dark", color("#1d1d20")),
        (
            "adwaita",
            "controls/switch/root/style/width",
            F::numeric(46.),
        ),
        (
            "adwaita",
            "controls/switch/root/style/height",
            F::numeric(26.),
        ),
        ("gtk", "colors/view/light", color("#ffffff")),
        ("gtk", "colors/view/dark", color("#2d2d2d")),
        ("gtk", "controls/button/root/style/border", F::numeric(1.)),
    ] {
        let mut table = parsed(look).expect("the recorded look");
        assert!(table.field("extends").is_none(), "{look}");
        assert_eq!(*at(&mut table, place), value, "{look} {place}");
    }
}
/// Alters one value of the measurements at a time and expects each to be named.
#[test]
fn a_measurement_that_does_not_fit_is_refused() {
    let text = |text: &str| F::Text(text.to_owned());
    let known = parsed("adwaita").expect("the recorded look");
    let measured = ["gtk", "gtk-default"].map(|name| {
        let file = parsed(&format!("measured/{name}"));
        file.expect("the measurements")
    });
    for (own, place, value, reason) in [
        (
            false,
            "cases/switch-checked/scenes/dark/measured/track",
            text("#112233"),
            "switch-checked shows #112233 at track in dark",
        ),
        (
            false,
            "cases/button/scenes/light/colors/1",
            text("#112233"),
            "title-bar draws label in #000006cc in light, not $text",
        ),
        (
            false,
            "cases/tooltip/parts/labels",
            F::List(Vec::new()),
            "Cannot read properties of undefined (reading 'frame')",
        ),
        (false, "cases/tooltip", F::Null, "no measured case tooltip"),
        (
            false,
            "system/libadwaita",
            F::Null,
            "the measurements name no version of libadwaita",
        ),
        (
            true,
            "cases/button-hovered/scenes/dark/measured/column/edge/0",
            text("#112233"),
            "button-hovered shows #112233 at column.edge.0 in dark",
        ),
        (
            true,
            "cases/button/scenes/dark/measured/column/fill/3",
            F::numeric(1.),
            "1 is no color",
        ),
        (
            true,
            "cases/number-field/parts/nodes",
            F::List(Vec::new()),
            "number-field has no node text",
        ),
    ] {
        let mut changed = measured[usize::from(own)].clone();
        *at(&mut changed, place) = value;
        let made = if own {
            gtk::look::gtk(&changed)
        } else {
            gtk::look::adwaita(&changed, &known)
        };
        let error = made.map(|_| ()).expect_err(place);
        assert!(error.contains(reason), "{place}: {error}");
    }
}

/// What the host would write of animations of one second, each value on the curve named.
#[cfg(test)]
fn seen_motion() -> F {
    let list = |values: &[f64]| F::List(values.iter().copied().map(F::numeric).collect());
    let times = || (0..=25).map(|frame| f64::from(frame) * 40.);
    let out = |at: f64| 1. - (1. - at / 1000.).powi(3);
    let samples = |samples: Vec<F>| F::object([("samples", F::List(samples))]);
    let sample = |at: f64, size: [f64; 2], row: Vec<F>, column: Vec<F>| {
        F::object([
            ("at", F::numeric(at)),
            ("size", list(&size)),
            ("row", F::List(row)),
            ("column", F::List(column)),
        ])
    };
    // Its child stays at the bottom while the height grows.
    let grows = |at: f64| {
        let height = 80. * out(at);
        let whole = list(&[0., 120., 0., 0., 255.]);
        let column = list(&[0., height, 80. - height, 0., 255.]);
        sample(at, [120., height], vec![whole], vec![column])
    };
    let fades = |at: f64| {
        let line = |length| vec![list(&[0., length, 0., 0., (255. * at / 1000.).round()])];
        sample(at, [120., 80.], line(120.), line(80.))
    };
    let slides = |at: f64| {
        let gone = 120. * out(at);
        let row = vec![
            list(&[0., 120. - gone, gone, 0., 255.]),
            list(&[120. - gone, gone, 0., 255., 255.]),
        ];
        let row = row
            .into_iter()
            .filter(|piece| piece.items()[1].number() > Some(0.));
        sample(at, [120., 80.], row.collect(), Vec::new())
    };
    let blends = |at: f64| {
        let line = |length| vec![list(&[0., length, 0., 255. * out(at), 255.])];
        sample(at, [120., 80.], line(120.), line(80.))
    };
    let knob = |at: f64| {
        let run = |color: &str, count| F::List(vec![F::Text(color.to_owned()), F::numeric(count)]);
        let row = vec![run("3584e4ff", 2. + 20. * out(at)), run("ffffffff", 20.)];
        F::object([("at", F::numeric(at / 5.)), ("row", F::List(row))])
    };
    // A turn takes 750 ms, and the arc is a quarter of 72 steps.
    let turns = |at: f64| {
        let begins = (at / 750. * 72.).round();
        let ink = |step: i32| (f64::from(step) - begins).rem_euclid(72.) < 18.;
        let ring: Vec<_> = (0..72)
            .map(|step| if ink(step) { 230. } else { 20. })
            .collect();
        F::object([("at", F::numeric(at)), ("turn", list(&ring))])
    };
    let case = |one: &dyn Fn(f64) -> F| samples(times().map(one).collect());
    F::object([
        ("defaults", F::object([("revealer", F::numeric(250.))])),
        ("size", list(&[120., 80.])),
        ("duration", F::numeric(1000.)),
        (
            "revealer",
            F::object([
                ("slide-down-show", case(&grows)),
                ("crossfade-show", case(&fades)),
                ("swing-down-show", F::Null),
            ]),
        ),
        (
            "stack",
            F::object([
                ("slide-left-forward", case(&slides)),
                ("crossfade-forward", case(&blends)),
                ("crossfade-size", case(&grows)),
            ]),
        ),
        ("switch", F::object([("on", case(&knob))])),
        ("spinner", F::object([("spinning", case(&turns))])),
    ])
}
#[test]
fn an_animation_is_recorded_with_its_curve() {
    // The recorded file keeps its form.
    let recorded = parsed("measured/gtk-motion").and_then(|facts| motion::json(&facts));
    assert_eq!(recorded, read("measured/gtk-motion"));
    let facts = motion::facts(&seen_motion()).expect("the curves");
    let of = |place: &str| lines::json(at(&mut facts.clone(), place)).expect("a move");
    for (place, seen) in [
        (
            "revealer/slide-down-show/height",
            r#"{"from": 0, "to": 80, "easing": "ease-out-3", "off": 0, "held": "end"}"#,
        ),
        (
            "revealer/crossfade-show/opacity",
            r#"{"from": 0, "to": 255, "easing": "linear", "off": 0.4}"#,
        ),
        (
            "stack/slide-left-forward/second x",
            r#"{"from": 106.16832, "to": 0, "easing": "ease-out-3", "off": 1.4}"#,
        ),
        (
            "stack/crossfade-forward",
            r#"{"page": {"from": 0, "to": 255, "easing": "ease-out-3", "off": 0}}"#,
        ),
        (
            "stack/crossfade-size",
            r#"{"height": {"from": 0, "to": 80, "easing": "ease-out-3", "off": 0}}"#,
        ),
        (
            "switch",
            r#"{"easing": "ease-out-3", "duration": 200, "off": 0}"#,
        ),
        ("spinner", r#"{"turnMs": 752, "arc": 0.25, "off": 0.01}"#),
    ] {
        assert_eq!(of(place), seen, "{place}");
    }
    // GTK turns this one in depth, which the host does not draw.
    assert!(facts.at("revealer").field("swing-down-show").is_none());
}
#[test]
fn a_motion_that_cannot_be_read_is_refused() {
    let none = || F::List(Vec::new());
    for (place, value, reason) in [
        ("size", none(), "the size does not have 2 numbers"),
        ("duration", F::Null, "the duration is not a number"),
        ("stack", F::Null, "stack is not a record"),
        ("switch", F::object([]), "no switch was seen"),
        ("switch/on/samples", none(), "on has no samples"),
        (
            "switch/on/samples/3/row",
            F::Null,
            "the row of a switch is not a list",
        ),
        (
            "revealer/crossfade-show/samples",
            F::Null,
            "the list of samples of crossfade-show is not a list",
        ),
        (
            "revealer/crossfade-show/samples/2/column",
            F::Null,
            "crossfade-show: a line of pixels is not a list",
        ),
        (
            "revealer/crossfade-show/samples/2/row/0/4",
            F::Null,
            "crossfade-show: a piece of a line is not a number",
        ),
        (
            "spinner/spinning/samples/4/turn",
            F::Null,
            "the ring of a spinner is not a list",
        ),
        (
            "spinner/spinning/samples/4/turn",
            F::List(vec![F::numeric(1.)]),
            "the rings of the spinner differ in length",
        ),
    ] {
        let mut seen = seen_motion();
        *at(&mut seen, place) = value;
        let error = motion::facts(&seen).map(|_| ()).expect_err(place);
        assert_eq!(error, reason, "{place}");
    }
}
