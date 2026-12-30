//! Checks of the rules on small pictures and models.

mod ledgers;
mod pictures;
mod places;
mod shapes;
mod texts;

use super::{
    Result,
    json::{Json, obj},
    pixels::{Color, Frame},
};
use crate::image::Image;
use std::path::Path;

const WHITE: Color = [255; 3];
const BLACK: Color = [0; 3];
const BLUE: Color = [0, 0, 255];

fn repo() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

fn frame(x: i32, y: i32, width: i32, height: i32) -> Frame {
    Frame::of(&obj! { "x" => x, "y" => y, "width" => width, "height" => height })
}

/// A rect of one color: its place, its size and its color.
type Block = ([usize; 2], [usize; 2], Color);

/// A picture of one ground with blocks on it, the later ones over the earlier.
fn picture([width, height]: [usize; 2], ground: Color, blocks: &[Block]) -> Image {
    let color_at = |at: usize| {
        let (column, row) = (at % width, at / width);
        let mut over = blocks.iter().rev();
        let block = over.find(|([x, y], [wide, high], _)| {
            (*x..x + wide).contains(&column) && (*y..y + high).contains(&row)
        });
        block.map_or(ground, |(_, _, color)| *color)
    };
    let pixels = (0..width * height).flat_map(color_at).map(|one| one as u8);
    Image {
        width,
        height,
        channels: 3,
        pixels: pixels.collect(),
    }
}

/// A JSON value written with single quotes.
fn json(text: &str) -> Result<Json> {
    super::json::parse(&text.replace('\'', "\""))
}

#[test]
fn density_comes_only_from_recorded_screens() -> Result<()> {
    use super::{
        native::Native,
        styles::{Styles, android_picture_density},
    };
    let data = super::json::read(&repo().join("rules/controls/measured/android-layouts.v1.json"))?;
    let system = &data["system"];
    let native = Native::new(repo());
    let styles = Styles {
        repo: repo(),
        native: &native,
        dimensions: super::dimensions,
    };
    let cases = &data["cases"];
    for scale in [1., 2.] {
        let density = android_picture_density(system, scale);
        assert_eq!(density, Some(scale));
        for name in ["layout.auto_size_step", "layout.auto_size_presets"] {
            let case = &cases[name];
            for scheme in ["light", "dark"] {
                assert!(!case["scenes"][scheme].is_none());
                let node = styles.android_tree(case, scheme, density)?;
                assert!(
                    node["unresolvedStyle"].is_none()
                        || node["unresolvedStyle"] == Json::Arr(vec![])
                );
                let declarations = node["style"].items();
                let get = |property: &str| {
                    let mut matches = declarations.iter().filter(|d| d["property"].is(property));
                    let d = matches.next().expect("missing style");
                    assert!(matches.next().is_none() && d["when"].is_none());
                    &d["value"]
                };
                assert!(get("glyphPlacement")["value"].is("pixel"));
                if name == "layout.auto_size_step" {
                    assert_eq!(
                        get("textFitStep"),
                        &obj! {"kind"=>"length","unit"=>"sp","value"=>7}
                    );
                } else {
                    assert!(!declarations.iter().any(|d| d["property"].is("textFitStep")));
                    assert!(get("textFitSizes")["value"].is(r#""12 17 40""#));
                }
            }
        }
    }
    for (record, scale) in [
        (Json::Absent, 2.),
        (obj! {}, 1.),
        (obj! {"scales"=>[2]}, 1.),
        (system.clone(), 1.5),
        (obj! {"scales"=>[3]}, 3.),
    ] {
        let density = android_picture_density(&record, scale);
        assert_eq!(density, None);
        let node = styles.android_tree(&cases["layout.auto_size_step"], "light", density)?;
        assert!(
            node["unresolvedStyle"]
                .items()
                .iter()
                .any(|d| d["reason"].str().is_some_and(|s| s.contains("density")))
        );
        assert!(
            !node["style"]
                .items()
                .iter()
                .any(|d| d["property"].is("glyphPlacement"))
        );
    }
    Ok(())
}
