//! `contentVibrancy` on an iPhone: content inside a material that shows as another shade of the
//! material behind it, whatever its own color is (UIKit `UIVibrancyEffect`).
//!
//! Measured on iOS 26.5 with white content on every material over twelve even grounds
//! (fixtures/native-materials), and with content of four colors over blocks of color
//! (the cases `vibrant-*` of scripts/platforms/value-cases). `label` keeps the color of the
//! content. For the others only the coverage of the content counts, and the shade is a straight
//! line of the brightness behind it with a part of the color around that. All the content of
//! one box is one shape: what lies on top of something else in it does not show.
//!
//! `glass-label` is what stands on the glass of the bars of iOS 26, read from the pictures of
//! scripts/platforms/ios-panels.mjs over white, black, red and blue.

use super::{
    material::{Level, Material},
    own,
};
use crate::{
    effect_group::straight,
    raster::Raster,
    shared::{
        painter::SharedPainter,
        style_values::{Values, keyword},
    },
};
use dui_layout::BoxNode;

/// The shade over a color behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Vibrancy {
    /// The shade over black.
    ground: f32,
    /// The part of the brightness behind it that is added.
    brightness: f32,
    /// The part that stays of how far a channel is from the brightness.
    color: f32,
    /// How much each channel counts in the brightness.
    weights: [f32; 3],
}

/// The brightness of a color by Rec. 601, which the effects of UIKit take, and by Rec. 709, which
/// the glass of iOS 26 takes.
const REC_601: [f32; 3] = [0.299, 0.587, 0.114];
const REC_709: [f32; 3] = [0.2126, 0.7152, 0.0722];

const fn shade(ground: f32, brightness: f32, color: f32) -> Vibrancy {
    Vibrancy {
        ground,
        brightness,
        color,
        weights: REC_601,
    }
}

/// The shade of a label on glass: the color behind it with another brightness.
const fn glass_label(ground: f32, brightness: f32) -> Vibrancy {
    Vibrancy {
        weights: REC_709,
        ..shade(ground, brightness, 1.0)
    }
}

impl Vibrancy {
    /// The vibrancy that starts at this box: that of its content, when the box around it has
    /// another one. Only the materials of an iPhone were measured.
    pub(super) fn of(painter: &SharedPainter<'_>, node: &BoxNode) -> Option<Self> {
        let values = own(painter, node)?;
        let style = keyword(values, "contentVibrancy")?;
        if keyword(values, "surfaceMaterialSystem") != Some("ios") {
            return None;
        }
        let context = painter.context;
        let around = |id: &str| context.parents.get(id).map(String::as_str);
        let styles = |id: &str| context.styles.get(id);
        let outer = around(&node.id).and_then(styles);
        if outer.and_then(|values| keyword(values, "contentVibrancy")) == Some(style) {
            return None;
        }
        let mut level = Level::Regular;
        let mut next = around(&node.id);
        while let Some(id) = next {
            if let Some(material) = styles(id).and_then(Material::of) {
                level = material.level();
                break;
            }
            next = around(id);
        }
        Self::on(style, level, painter.dark(&node.id))
    }

    /// The shade of a style on a material; `None` for content that keeps its own color.
    fn on(style: &str, level: Level, dark: bool) -> Option<Self> {
        let thin = matches!(level, Level::UltraThin | Level::Thin);
        let chrome = matches!(level, Level::Chrome | Level::Bar);
        Some(match (style, dark) {
            ("secondary-label", false) if thin => shade(0.048, 0.554, 1.1),
            ("secondary-label", false) => shade(0.04, 0.507, 2.0),
            ("secondary-label", true) if thin => shade(0.538, 0.424, 1.0),
            ("secondary-label", true) => shade(0.555, 0.408, 1.5),
            ("tertiary-label", false) if thin => shade(0.02, 0.741, 1.0),
            ("tertiary-label", true) if thin => shade(0.319, 0.662, 1.2),
            ("tertiary-label" | "separator", false) => shade(0.012, 0.732, 1.7),
            ("tertiary-label" | "separator", true) => shade(0.299, 0.682, 1.7),
            ("quaternary-label" | "secondary-fill", false) => shade(0.0, 0.852, 1.4),
            ("quaternary-label" | "secondary-fill", true) => shade(0.181, 0.819, 1.4),
            ("fill", false) if chrome => shade(0.097, 0.502, 1.5),
            ("fill", false) => shade(0.066, 0.37, 2.0),
            ("fill", true) if chrome => shade(0.461, 0.446, 0.75),
            ("fill", true) => shade(0.5, 0.5, 1.75),
            ("tertiary-fill", false) => shade(-0.084, 1.01, 1.25),
            ("tertiary-fill", true) => shade(0.123, 0.96, 1.1),
            ("glass-label", false) => glass_label(0.0, 0.099),
            ("glass-label", true) => glass_label(0.948, 0.055),
            _ => return None,
        })
    }

    fn over(self, behind: [f32; 3]) -> [f32; 3] {
        let luma: f32 = behind
            .iter()
            .zip(self.weights)
            .map(|(part, weight)| part * weight)
            .sum();
        behind.map(|part| {
            let shown = self.ground + self.brightness * luma + self.color * (part - luma);
            shown.clamp(0.0, 1.0)
        })
    }

    /// Gives the pixels of `content` the shade of what `behind` shows at the same place.
    pub(super) fn color(self, content: &mut Raster, behind: &Raster) {
        let (left, top) = (content.left - behind.left, content.top - behind.top);
        for (at, pixel) in content.pixels.iter_mut().enumerate() {
            let alpha = pixel[3];
            if alpha <= 0.0 {
                continue;
            }
            let at = at as i32;
            let (column, row) = (at % content.width + left, at / content.width + top);
            let inside = (0..behind.width).contains(&column) && (0..behind.height).contains(&row);
            let under = inside.then(|| behind.pixels[(row * behind.width + column) as usize]);
            let [red, green, blue] = self.over(straight(under.unwrap_or_default()));
            *pixel = [red * alpha, green * alpha, blue * alpha, alpha];
        }
    }
}

/// Why the vibrancy of a box is not drawn, if it is not.
pub(in crate::shared) fn support(values: &Values) -> Result<(), &'static str> {
    match keyword(values, "contentVibrancy") {
        None | Some("none") => Ok(()),
        // The box of the material itself draws the material.
        Some(_) if Material::of(values).is_some() => Err(PLACE),
        Some(_) if keyword(values, "surfaceMaterialSystem") == Some("ios") => Ok(()),
        Some(_) => Err(SYSTEM),
    }
}

const SYSTEM: &str = "only how content takes color from the materials of an iPhone was measured";
const PLACE: &str = "vibrancy is drawn inside a material, not on the box of the material";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;

    const MEASURED: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/native-materials/iphone.json"
    ));

    fn level(name: &str) -> Option<Level> {
        Some(match name {
            "systemUltraThinMaterial" => Level::UltraThin,
            "systemThinMaterial" => Level::Thin,
            "systemMaterial" => Level::Regular,
            "systemThickMaterial" => Level::Thick,
            "systemChromeMaterial" => Level::Chrome,
            _ => return None,
        })
    }

    fn bytes(value: &serde_json::Value) -> [f32; 3] {
        [0, 1, 2].map(|at| value[at].as_f64().expect("a number") as f32)
    }

    /// Every style on every material of UIKit over every ground, from the color that the
    /// material shows there.
    #[test]
    fn content_has_the_shades_of_an_iphone() {
        let measured: serde_json::Value = serde_json::from_str(MEASURED).expect("measured");
        let styles = measured["vibrancies"].as_array().expect("styles");
        let mut checked = 0;
        for one in measured["materials"].as_array().expect("materials") {
            let Some(level) = level(one["material"].as_str().expect("name")) else {
                continue;
            };
            let dark = one["dark"] == true;
            for even in one["even"].as_array().expect("grounds") {
                let behind = bytes(&even["shown"]).map(|part| part / 255.0);
                for (style, shown) in styles.iter().zip(even["vibrant"].as_array().expect("it")) {
                    let name = style.as_str().expect("style").replace("Label", "-label");
                    let name = name.replace("Fill", "-fill");
                    let shown = bytes(shown);
                    let Some(vibrancy) = Vibrancy::on(&name, level, dark) else {
                        assert_eq!((name.as_str(), shown), ("label", [255.0; 3]));
                        continue;
                    };
                    for (drawn, shown) in vibrancy.over(behind).into_iter().zip(shown) {
                        let drawn = drawn * 255.0;
                        let case = format!("{name} {level:?} {dark} {behind:?}: {drawn} {shown}");
                        assert!((drawn - shown).abs() < 4.5, "{case}");
                    }
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 5 * 2 * 12 * 7);
    }

    /// The words of a bar button on its glass over a white, a black, a red and a blue bar.
    #[test]
    fn a_label_on_glass_has_the_shade_of_an_iphone() {
        for (dark, glass, shown) in [
            (false, [253.0, 253.0, 253.0], [25.0, 25.0, 25.0]),
            (false, [255.0, 154.0, 154.0], [97.0, 0.0, 0.0]),
            (false, [171.0, 195.0, 255.0], [0.0, 20.0, 80.0]),
            (true, [19.0, 19.0, 19.0], [243.0, 243.0, 243.0]),
            (true, [169.0, 9.0, 9.0], [255.0, 210.0, 210.0]),
            (true, [38.0, 69.0, 161.0], [215.0, 246.0, 255.0]),
        ] {
            let vibrancy = Vibrancy::on("glass-label", Level::Regular, dark).expect("a shade");
            let drawn = vibrancy.over(glass.map(|part| part / 255.0));
            for (drawn, shown) in drawn.into_iter().zip::<[f32; 3]>(shown) {
                let drawn = drawn * 255.0;
                assert!((drawn - shown).abs() < 2.5, "{glass:?}: {drawn} {shown}");
            }
        }
    }

    #[test]
    fn only_the_vibrancy_of_an_iphone_is_drawn() {
        let with = |pairs: &[(&str, &str)]| {
            let word = |(name, value): &(&str, &str)| {
                ((*name).to_owned(), RValue::Keyword((*value).to_owned()))
            };
            support(&pairs.iter().map(word).collect())
        };
        let (vibrant, phone) = (
            ("contentVibrancy", "fill"),
            ("surfaceMaterialSystem", "ios"),
        );
        assert_eq!(with(&[vibrant, phone]), Ok(()));
        assert_eq!(with(&[vibrant]), Err(SYSTEM));
        assert_eq!(with(&[("contentVibrancy", "none")]), Ok(()));
        assert_eq!(
            with(&[vibrant, phone, ("surfaceMaterial", "thin")]),
            Err(PLACE)
        );
    }
}
