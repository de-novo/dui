//! The system materials of an iPhone (`surfaceMaterialSystem: ios`), measured on iOS 26.5 with
//! twelve even grounds and an edge between black and white (fixtures/native-materials).
//!
//! UIKit gives the backdrop a brightness by a curve of its own, keeps a part of how far each
//! channel is from it, and blurs the result. SwiftUI's materials are those of UIKit: its
//! ultra-thick one is the thick one, and its bar is the chrome one. Beside an edge of the box
//! the blur divides by the part of it inside, which the pixels over blocks of color show.

use super::material::Level;
use crate::color_filter::{Step, Toned};

/// The brightness that a material gives grounds of 0, 1/4, 1/2, 3/4 and 1, and the part of
/// the color that it keeps.
type Curve = ([f32; 5], f32);

fn curve(level: Level, dark: bool) -> Curve {
    match (level, dark) {
        (Level::UltraThin, false) => ([0.344, 0.508, 0.665, 0.822, 0.959], 0.55),
        (Level::UltraThin, true) => ([0.120, 0.250, 0.391, 0.540, 0.696], 0.55),
        (Level::Thin, false) => ([0.559, 0.690, 0.789, 0.875, 0.961], 0.54),
        (Level::Thin, true) => ([0.122, 0.216, 0.299, 0.385, 0.493], 0.54),
        (Level::Regular, false) => ([0.773, 0.816, 0.879, 0.932, 0.961], 0.37),
        (Level::Regular, true) => ([0.120, 0.208, 0.252, 0.281, 0.324], 0.375),
        (Level::Thick | Level::UltraThick, false) => ([0.913, 0.924, 0.945, 0.961, 0.961], 0.175),
        (Level::Thick | Level::UltraThick, true) => ([0.121, 0.153, 0.165, 0.161, 0.145], 0.18),
        (Level::Chrome | Level::Bar, false) => ([0.702, 0.829, 0.942, 1.0, 0.971], 0.27),
        (Level::Chrome | Level::Bar, true) => ([0.074, 0.235, 0.292, 0.312, 0.343], 0.505),
    }
}

/// The standard deviation of the blur in points.
fn deviation(level: Level) -> f32 {
    match level {
        Level::UltraThin | Level::Chrome | Level::Bar => 22.5,
        Level::Thin => 29.5,
        Level::Regular => 30.0,
        Level::Thick | Level::UltraThick => 46.0,
    }
}

/// What the material does to the pixels behind the box. The curve comes before the blur: an
/// edge never shows a brightness beyond those of its two sides.
pub(super) fn steps(level: Level, dark: bool) -> Vec<Step> {
    let (brightness, color) = curve(level, dark);
    let ground = if dark { 0.0 } else { 1.0 };
    vec![
        Step::Toned(Toned {
            brightness,
            color,
            ground,
        }),
        Step::BlurInside(deviation(level)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEASURED: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/native-materials/iphone.json"
    ));

    fn level(name: &str) -> Level {
        match name {
            "systemUltraThinMaterial" | "ultraThinMaterial" => Level::UltraThin,
            "systemThinMaterial" | "thinMaterial" => Level::Thin,
            "systemMaterial" | "regularMaterial" => Level::Regular,
            "systemThickMaterial" | "thickMaterial" => Level::Thick,
            "ultraThickMaterial" => Level::UltraThick,
            "systemChromeMaterial" => Level::Chrome,
            "bar" => Level::Bar,
            other => panic!("no level for {other}"),
        }
    }

    fn numbers(value: &serde_json::Value) -> Vec<f32> {
        let list = value.as_array().expect("a list");
        list.iter()
            .map(|one| one.as_f64().expect("a number") as f32)
            .collect()
    }

    /// Every ground under every material of the iPhone, within the rounding of its pixels.
    #[test]
    fn materials_have_the_colors_of_an_iphone() {
        let measured: serde_json::Value = serde_json::from_str(MEASURED).expect("measured");
        let materials = measured["materials"].as_array().expect("materials");
        assert_eq!(materials.len(), 22);
        for one in materials {
            let (name, dark) = (one["material"].as_str().expect("name"), one["dark"] == true);
            let Step::Toned(toned) = steps(level(name), dark)[0] else {
                panic!("the curve comes first");
            };
            for even in one["even"].as_array().expect("grounds") {
                let behind = numbers(&even["ground"]);
                let shown = numbers(&even["shown"]);
                let drawn = toned.over([behind[0], behind[1], behind[2]].map(|c| c / 255.0), 1.0);
                for (drawn, shown) in drawn.into_iter().zip(shown) {
                    let drawn = drawn.clamp(0.0, 1.0) * 255.0;
                    let case = format!("{name} {dark} {behind:?}: {drawn} for {shown}");
                    assert!((drawn - shown).abs() < 4.5, "{case}");
                }
            }
        }
    }
}
