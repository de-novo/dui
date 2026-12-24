//! The system materials of Apple platforms (`surfaceMaterial`, `materialActivity`): what is
//! behind the box, blurred and more saturated, under a see-through color and held below or
//! above a limit.
//!
//! The numbers are those of the layers macOS 26.5 makes for SwiftUI's `Material` in a light and
//! a dark window, and for UIKit's `systemChromeMaterial` in Mac Catalyst. The pixels of a window
//! confirm them: the radius of the blur is its standard deviation in points, the colors are mixed
//! in Display P3, and only what is behind the box is read. In a window that is not active a
//! material is one opaque color. macOS lays 5 % of the color of the desktop picture over a
//! material; a model has no desktop, so this is left out. An iPhone has materials of its own
//! (`surfaceMaterialSystem: ios`, see `phone_material`).

use crate::{
    color_filter::{Limit, Step, Tinted},
    shared::style_values::{Values, keyword},
};

/// How a material looks in one color scheme.
struct Look {
    saturation: f32,
    /// The grey over the blurred backdrop, and its opacity.
    grey: f32,
    opacity: f32,
    limit: Option<Limit>,
    /// The grey in a window that is not active.
    inactive: f32,
}

/// A material and the window it is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Material {
    level: Level,
    active: bool,
    phone: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Level {
    UltraThin,
    Thin,
    Regular,
    Thick,
    UltraThick,
    Bar,
    Chrome,
}

impl Level {
    fn look(self, dark: bool) -> Look {
        // The saturation, the opacity of the grey and the limit.
        let (light, night) = match self {
            Self::UltraThin => ([1.8, 0.36, 0.975], [1.6, 0.4, 0.08]),
            Self::Thin => ([1.9, 0.48, 0.96], [1.8, 0.5, 0.095]),
            Self::Regular => ([2.0, 0.6, 0.945], [2.0, 0.6, 0.11]),
            Self::Thick => ([2.1, 0.72, 0.93], [2.2, 0.7, 0.125]),
            Self::UltraThick => ([2.2, 0.84, 0.915], [2.4, 0.8, 0.14]),
            Self::Bar => return Look::plain(if dark { 0.1176 } else { 1.0 }),
            Self::Chrome => return Look::plain(if dark { 0.2353 } else { 0.9922 }),
        };
        let [saturation, opacity, limit] = if dark { night } else { light };
        Look {
            saturation,
            grey: if dark { 0.1569 } else { 0.9646 },
            opacity,
            limit: Some(if dark {
                Limit::Least(limit)
            } else {
                Limit::Most(limit)
            }),
            inactive: if dark { 0.1569 } else { 0.9412 },
        }
    }

    /// The standard deviation of the blur in points.
    fn deviation(self) -> f32 {
        match self {
            Self::Chrome => 30.0,
            Self::UltraThin
            | Self::Thin
            | Self::Regular
            | Self::Thick
            | Self::UltraThick
            | Self::Bar => 60.0,
        }
    }
}

impl Look {
    /// One grey over the blur, without a change of the colors behind it.
    fn plain(grey: f32) -> Self {
        Self {
            saturation: 1.0,
            grey,
            opacity: 0.8,
            limit: None,
            inactive: grey,
        }
    }
}

impl Material {
    /// The material of a box; `None` without one, and for glass (see `glass`).
    pub(super) fn of(values: &Values) -> Option<Self> {
        let level = match keyword(values, "surfaceMaterial")? {
            "ultra-thin" => Level::UltraThin,
            "thin" => Level::Thin,
            "regular" => Level::Regular,
            "thick" => Level::Thick,
            "ultra-thick" => Level::UltraThick,
            "bar" => Level::Bar,
            "chrome" => Level::Chrome,
            _ => return None,
        };
        // A card shows an active window. UIKit has no other look for its bars.
        let active =
            level == Level::Chrome || keyword(values, "materialActivity") != Some("inactive");
        let phone = keyword(values, "surfaceMaterialSystem") == Some("ios");
        Some(Self {
            level,
            active,
            phone,
        })
    }

    pub(super) fn level(self) -> Level {
        self.level
    }

    /// What it does to the pixels behind the box.
    pub(super) fn steps(self, dark: bool) -> Vec<Step> {
        if self.phone {
            return super::phone_material::steps(self.level, dark);
        }
        let look = self.level.look(dark);
        if !self.active {
            return vec![Step::Tinted(Tinted {
                saturation: 1.0,
                grey: look.inactive,
                opacity: 1.0,
                limit: None,
            })];
        }
        vec![
            Step::Blur(self.level.deviation()),
            Step::Tinted(Tinted {
                saturation: look.saturation,
                grey: look.grey,
                opacity: look.opacity,
                limit: look.limit,
            }),
        ]
    }
}

/// Whether the box shows a system material or glass.
pub(crate) fn is_drawn(values: &Values) -> bool {
    Material::of(values).is_some() || super::glass::is_drawn(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RValue, raster::Raster};
    use gpui::{Bounds, point, px, size};

    /// The color, from 0 to 255, that a material gives an even backdrop.
    fn over(level: &str, activity: &str, dark: bool, behind: [f32; 3]) -> [f32; 3] {
        let word = |name: &str, value: &str| (name.to_owned(), RValue::Keyword(value.to_owned()));
        let values = Values::from([
            word("surfaceMaterial", level),
            word("materialActivity", activity),
        ]);
        let material = Material::of(&values).expect("material");
        let area = Bounds::new(point(px(0.0), px(0.0)), size(px(4.0), px(4.0)));
        let mut raster = Raster::new(area, 1.0).expect("raster");
        raster.pixels.fill([behind[0], behind[1], behind[2], 1.0]);
        // The blur leaves an even backdrop as it is.
        let steps = material.steps(dark);
        let last = steps.last().expect("step").clone();
        crate::effect_group::apply(&mut raster, &[last], 1.0, 0, area);
        let [red, green, blue, alpha] = raster.pixels[0];
        assert!((alpha - 1.0).abs() < 1e-6);
        [red, green, blue].map(|part| part * 255.0)
    }

    /// Pixels of a window of macOS 26.5. The layer of the desktop picture was a grey of 40, and
    /// it is taken out of the expected colors here.
    #[test]
    fn materials_have_the_colors_of_macos() {
        let red = [0.8, 0.3, 0.2];
        let blue = [0.2, 0.4, 0.7];
        let dark_grey = [0.2; 3];
        for (level, dark, behind, window) in [
            ("ultra-thin", false, dark_grey, [117.0, 117.0, 117.0]),
            ("ultra-thin", false, blue, [92.0, 152.0, 233.0]),
            ("regular", false, red, [242.0, 164.0, 145.0]),
            ("regular", false, blue, [144.0, 184.0, 235.0]),
            ("ultra-thin", true, red, [166.0, 50.0, 25.0]),
            ("ultra-thin", true, blue, [27.0, 77.0, 147.0]),
            ("regular", true, red, [140.0, 44.0, 23.0]),
            ("regular", true, blue, [24.0, 65.0, 123.0]),
        ] {
            let drawn = over(level, "auto", dark, behind);
            for (drawn, window) in drawn.into_iter().zip(window) {
                let with_desktop = drawn * 0.95 + 40.0 * 0.05;
                let name = format!("{level} {dark} {behind:?}: {with_desktop} {window}");
                assert!((with_desktop - window).abs() < 6.0, "{name}");
            }
        }
        for (behind, window) in [(dark_grey, 214.0), ([0.6; 3], 235.0)] {
            assert!((over("bar", "active", false, behind)[0] - window).abs() < 1.0);
        }
    }

    #[test]
    fn a_material_in_an_inactive_window_is_one_color() {
        for behind in [[0.0; 3], [1.0, 0.0, 0.0]] {
            assert!((over("thin", "inactive", false, behind)[1] - 240.0).abs() < 0.5);
            assert!((over("thick", "inactive", true, behind)[1] - 40.0).abs() < 0.5);
        }
    }

    #[test]
    fn glass_is_no_blurred_grey() {
        for (word, drawn) in [("none", false), ("glass", true), ("glass-clear", true)] {
            let value = RValue::Keyword(word.to_owned());
            let values = Values::from([("surfaceMaterial".into(), value)]);
            assert_eq!((Material::of(&values), is_drawn(&values)), (None, drawn));
        }
    }
}
