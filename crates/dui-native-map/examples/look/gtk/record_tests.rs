use super::*;
use crate::pictures::{
    Along::{X, Y},
    Rect,
};
use std::{fs::File, path::PathBuf};

const NAMES: [&str; 3] = ["gtk", "gtk-default", "gtk-styles"];
fn recorded(name: &str) -> (String, F) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules/controls/measured");
    let file = folder.join(format!("{name}.v1.json"));
    (text(&file).expect(name), json(&file).expect(name))
}
fn parsed(text: &str) -> F {
    serde_json::from_str(text).expect("facts")
}
/// A 2x picture of a control of this size, painted by the place in points.
fn painted(width: f64, height: f64, paint: impl Fn(f64, f64) -> [u8; 3]) -> Picture {
    let [width, height] = [width, height].map(|side| ((side + 2. * MARGIN) * 2.) as i64);
    let place = |at: i64| (at as f64 + 0.5) / 2. - MARGIN;
    let rows = (0..height).flat_map(|y| (0..width).map(move |x| (place(x), place(y))));
    Picture {
        width,
        height,
        channels: 3,
        pixels: rows.flat_map(|(x, y)| paint(x, y)).collect(),
    }
}
fn inside(x: f64, y: f64, area: Rect, radius: f64) -> bool {
    let beside = |at: f64, from: f64, length: f64| {
        let (from, to) = (from + radius, from + length - radius);
        (from - at).max(at - to).max(0.)
    };
    beside(x, area.x, area.width).hypot(beside(y, area.y, area.height)) < radius.max(0.01)
}
const BOX: Rect = Rect {
    x: 0.,
    y: 0.,
    width: 60.,
    height: 40.,
};

#[test]
fn the_recorded_files_keep_their_form() {
    for name in NAMES {
        let (text, facts) = recorded(name);
        assert!(
            crate::indented::document(&facts).expect(name) == text,
            "{name}"
        );
    }
}
#[test]
fn a_picture_shows_paints_corners_runs_and_marks() {
    // Half of a blue, over black and over white.
    let on = |ground: u8| {
        painted(60., 40., move |x, y| match inside(x, y, BOX, 9.) {
            true => [ground / 2, ground / 2, ground / 2 + 100],
            false => [ground; 3],
        })
    };
    let dot = Rect {
        x: 20.,
        y: 10.,
        width: 6.,
        height: 4.,
    };
    let shot = Shot {
        seen: painted(60., 40., |x, y| match inside(x, y, dot, 0.) {
            true => [255, 0, 0],
            false => [250; 3],
        }),
        pair: Some([on(0), on(255)]),
    };
    assert_eq!(shot.paint((30., 20.)), "#0000c780");
    assert_eq!(shot.paint((-4., 20.)), "#00000000");
    assert_eq!(shot.color(22., 12.), "#ff0000");
    assert_eq!(shot.strongest(BOX), 0.502);
    assert!((shot.radius(BOX) - 9.).abs() < 0.2, "{}", shot.radius(BOX));
    assert!((shot.shadowed_radius(BOX) - 9.).abs() < 0.2);
    for (along, across, expected) in [
        (
            X,
            20.,
            r##"[[-4,4,"#00000000"],[0,60,"#0000c780"],[60,2,"#00000000"]]"##,
        ),
        (
            Y,
            30.,
            r##"[[-4,4,"#00000000"],[0,40,"#0000c780"],[40,22,"#00000000"]]"##,
        ),
    ] {
        let runs = shot
            .runs(along, across, -4., 62.)
            .iter()
            .map(|run| run.fact())
            .collect();
        assert_eq!(flat(&F::List(runs), "").as_deref(), Ok(expected));
    }
    let mark = r##"{"x":20,"y":10,"width":6,"height":4,"area":24,"color":"#ff0000"}"##;
    assert_eq!(flat(&shot.mark(BOX), "").as_deref(), Ok(mark));
    assert_eq!(shot.mark(Rect { width: 10., ..BOX }), F::Null);
}
/// Reads every recorded control from a picture of nothing but two cells and expects the parts
/// that the record has.
#[test]
fn each_kind_is_read_for_the_parts_that_are_recorded() {
    let cells = Rect {
        x: 80.,
        y: 4.,
        width: 60.,
        height: 400.,
    };
    let paint = |x, y| {
        if inside(x, y, cells, 0.) {
            [0, 0, 200]
        } else {
            [9; 3]
        }
    };
    // The same on both grounds: nothing shows through.
    let seen = painted(470., 420., paint);
    let shot = Shot {
        pair: Some([seen.clone(), seen.clone()]),
        seen,
    };
    let mut read = 0;
    for (name, own) in [("gtk", false), ("gtk-default", true)] {
        for (id, one) in recorded(name).1.at("cases").pairs() {
            let case = probes::Case::new(one).expect(id);
            let facts = probes::read(&shot, &case, own).expect(id);
            let seen = one.at("scenes").at("light").field("measured");
            assert_eq!(facts.is_some(), seen.is_some(), "{id}");
            let (Some(facts), Some(seen)) = (facts, seen) else {
                continue;
            };
            // Only a box with a fill has a corner, and only a line of the plane that is not black.
            let clear = seen.string("fill") == Some("#00000000");
            let names = |facts: &F| {
                let names = facts.pairs().iter().map(|(name, _)| name.clone());
                names
                    .filter(|name| !(clear && name == "radius"))
                    .collect::<Vec<_>>()
            };
            assert_eq!(names(&facts), names(seen), "{id}");
            read += 1;
        }
    }
    assert!(read > 500, "{read}");
}

/// A folder as the host writes it, removed at the end.
struct Host(PathBuf);
impl Drop for Host {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Host {
    fn new(name: &str) -> Self {
        let name = format!("dui-gtk-{name}-{}", std::process::id());
        let host = Self(std::env::temp_dir().join(name));
        fs::create_dir_all(host.0.join("pictures")).expect("a folder");
        host.write("packages.txt", "libgtk-4-1:amd64 4.24.1\nlibpango 1.58\n");
        host
    }
    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).expect(name);
    }
    fn draw(&self, name: &str, fill: [u8; 3]) {
        let paint = |x, y| {
            if inside(x, y, BOX, 0.) {
                fill
            } else {
                [240; 3]
            }
        };
        let picture = painted(60., 40., paint);
        let file = self.0.join("pictures").join(format!("{name}.png"));
        let file = File::create(file).expect(name);
        let mut file = png::Encoder::new(file, picture.width as u32, picture.height as u32);
        file.set_color(png::ColorType::Rgb);
        let mut file = file.write_header().expect(name);
        file.write_image_data(&picture.pixels).expect(name);
    }
}
const SYSTEM: &str =
    r#""os":"Ubuntu","gtk":"4.24.1","theme":"gtk","scale":SCALE,"scaleFactor":SCALE"#;
fn facts(scale: &str, cases: &str) -> String {
    let system = SYSTEM.replace("SCALE", scale);
    format!(r#"{{"system":{{{system}}},"cases":{{{cases}}}}}"#)
}
fn case(id: &str, kind: &str) -> String {
    let scenes = r##""light":{"colors":{"1":"#000000"},"picture":"p"},"dark":{"colors":{"1":"#ffffff"}},"light-inactive":{"colors":{"1":"#000000"}},"dark-inactive":{"colors":{"1":"#ffffff"}}"##;
    format!(
        r#""{id}":{{"id":"{id}","kind":"{kind}","source":"Gtk","states":[],"geometry":{{"frame":{{"width":60,"height":40}}}},"parts":{{"labels":[],"nodes":[]}},"scenes":{{{scenes}}}}}"#
    )
}
#[test]
fn a_run_of_the_host_becomes_a_document() {
    let host = Host::new("controls");
    let error = |host: &Host| controls(&host.0).map(|_| ()).expect_err("no document");
    assert!(error(&host).contains("has no facts-*.json"));
    host.write("facts-1-1.json", &facts("1", &case("button", "button")));
    host.write("facts-1-0.json", &facts("1", &case("status", "status-bar")));
    host.write("facts-2-0.json", &facts("2", ""));
    assert!(error(&host).contains("button-light@2x.png"));
    for (scene, fill) in [
        ("light", [200, 0, 0]),
        ("dark", [0, 200, 0]),
        ("light-inactive", [200, 0, 0]),
        ("dark-inactive", [0, 0, 200]),
    ] {
        host.draw(&format!("button-{scene}@2x"), fill);
    }
    let (name, document) = controls(&host.0).expect("a document");
    assert_eq!(name, "gtk-default");
    let cases = document.at("cases");
    let scenes = cases.at("button").at("scenes");
    let column = |color: &str| {
        format!(
            r##"{{"edge":["{color}","{color}"],"fill":["{color}","{color}","{color}","{color}"],"below":"#f0f0f0"}}"##
        )
    };
    let shown = |color: &str| {
        let column = column(color);
        format!(r##"{{"fill":"{color}","radius":0,"column":{column}}}"##)
    };
    let source = "Measured by scripts/platforms/gtk-host on Ubuntu, GTK 4.24.1";
    assert_eq!(document.string("source"), Some(source));
    for (found, expected) in [
        (
            document.at("system"),
            r#"{"os":"Ubuntu","gtk":"4.24.1","theme":"gtk","scales":[1,2],"packages":{"libgtk-4-1:amd64":"4.24.1","libpango":"1.58"}}"#.to_owned(),
        ),
        (
            document.at("colors"),
            r##"{"window":{"light":"#f0f0f0","dark":"#f0f0f0"},"windowInactive":{"light":"#f0f0f0","dark":"#f0f0f0"}}"##.to_owned(),
        ),
        (
            scenes,
            format!(
                r##"{{"light":{{"colors":{{"1":"#000000"}},"measured":{}}},"dark":{{"colors":{{"1":"#ffffff"}},"measured":{}}},"light-inactive":{{}},"dark-inactive":{{"colors":{{"1":"#ffffff"}},"measured":{}}}}}"##,
                shown("#c80000"),
                shown("#00c800"),
                shown("#0000c8"),
            ),
        ),
        // The host draws it, but nothing is read from its pictures.
        (
            cases.at("status").at("scenes").at("light"),
            r##"{"colors":{"1":"#000000"}}"##.to_owned(),
        ),
    ] {
        assert_eq!(flat(found, ""), Ok(expected));
    }
    let button = case("button", "button");
    for (from, to, reason) in [
        (
            r#""states":[]"#,
            r#""states":{}"#,
            "button in light: the states is not a list",
        ),
        (
            r#""width":60"#,
            r#""width":"60""#,
            "button in light: a frame has no width",
        ),
        (
            r#""kind":"button""#,
            r#""kind":"checkbox""#,
            "button in light: checkbox has no check",
        ),
        (r#""id":"button","#, "", "a case has no id"),
    ] {
        host.write("facts-1-1.json", &facts("1", &button.replace(from, to)));
        assert_eq!(error(&host), reason);
    }
}
#[test]
fn the_style_cases_keep_their_facts() {
    let host = Host::new("styles");
    let cases = r#""style-a":{"kind":"style","geometry":{"frame":{"width":60,"height":40}}}"#;
    for scale in ["1", "2"] {
        host.write(&format!("styles-{scale}.json"), &facts(scale, cases));
    }
    host.draw("style-a-light@1x", [0; 3]);
    assert!(
        styles(&host.0)
            .expect_err("one scheme")
            .contains("style-a-dark@1x.png")
    );
    host.draw("style-a-dark@1x", [0; 3]);
    let document = styles(&host.0).expect("a document");
    assert_eq!(*document.at("cases"), parsed(&format!("{{{cases}}}")));
    let colors = parsed(r##"{"window":{"light":"#f0f0f0","dark":"#f0f0f0"}}"##);
    assert_eq!(*document.at("colors"), colors);
}
