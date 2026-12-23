//! The numbers of a control that a look can name: those the app states and those that follow
//! from them.

use super::{
    draw::Scene,
    hsv::Hsv,
    repetition::Repetition,
    value::{Context, color},
};
use crate::source_model::{StyleProperty as P, StyleValue as V};

impl Scene<'_> {
    /// A number by the name a look uses, or `None` when the control does not have it.
    pub(super) fn computed(&self, name: &str) -> Result<Option<f64>, String> {
        let (low, high) = self.range();
        let fraction = |name: &str| self.fraction(name);
        Ok(match name {
            "value" | "start" | "neutral" => fraction(name),
            // How much of the range a second number of it takes, such as what has loaded.
            "secondaryShare" => fraction("secondary"),
            "rest" => fraction("value").map(|value| 1.0 - value),
            "neutral-rest" => fraction("neutral").map(|neutral| 1.0 - neutral),
            "span" => fraction("value")
                .zip(fraction("start"))
                .map(|(value, start)| (value - start).max(0.0)),
            "item" => self.item.map(Repetition::place),
            // How many of the repetitions of a part come after this one, as a share of all.
            "later" => self.item.map(Repetition::later),
            // Where the number a repetition of `each:` stands for lies in the range.
            "each" => self.each,
            // How often the part up to the value fits into the whole range.
            "whole" => fraction("value").map(|value| if value > 0.0 { 1.0 / value } else { 0.0 }),
            // The range in whole units, and how far into it the value lies.
            "units" => Some((high - low).max(0.0).round()),
            // One whole unit as a share of the range.
            "unit" => {
                let units = (high - low).max(0.0).round();
                Some(if units > 0.0 { 1.0 / units } else { 0.0 })
            }
            "level" => self.raw("value").map(|value| value - low),
            // The app's own color in the coordinates of a color plane.
            "hue" | "saturation" | "brightness" => self.author_color()?.map(|color| match name {
                "hue" => color.hue,
                "saturation" => color.saturation,
                _ => color.brightness,
            }),
            _ => self.raw(name),
        })
    }

    fn range(&self) -> (f64, f64) {
        let low = self.raw("minimum").unwrap_or(0.0);
        (low, self.raw("maximum").unwrap_or(1.0))
    }

    /// Where a number lies in the range of the control, from 0 to 1.
    pub(super) fn fraction(&self, name: &str) -> Option<f64> {
        let (low, high) = self.range();
        self.raw(name).map(|value| {
            if high > low {
                ((value - low) / (high - low)).clamp(0.0, 1.0)
            } else {
                0.0
            }
        })
    }

    fn author_color(&self) -> Result<Option<Hsv>, String> {
        Ok(match self.author(P::AccentColor) {
            Some(V::Color { value, .. }) => Some(Hsv::of(&color(&value, self)?)),
            Some(_) | None => None,
        })
    }

    /// A number as the app states it, or as the platform assumes it.
    pub(super) fn raw(&self, name: &str) -> Option<f64> {
        let stated = self.control.numbers.get(name);
        stated.or_else(|| self.look.defaults.get(name)).copied()
    }
}
