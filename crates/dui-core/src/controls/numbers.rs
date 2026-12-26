//! The numbers of a control that a look can name: those the app states and those that follow
//! from them.

use super::{
    draw::Scene,
    hsv::Hsv,
    repetition::Repetition,
    value::{Context, channels, color},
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
            "start-rest" => fraction("start").map(|start| 1.0 - start),
            "secondary-rest" => fraction("secondary").map(|secondary| 1.0 - secondary),
            "span" => fraction("value")
                .zip(fraction("start"))
                .map(|(value, start)| (value - start).max(0.0)),
            "item" => self.item.map(Repetition::place),
            // How many of the repetitions of a part come after this one, as a share of all.
            "later" => self.item.map(Repetition::later),
            // As above, but the first and last repetitions lie at the endpoints.
            "to-end" => self.item.map(|item| {
                (item.count - 1 - item.index) as f64 / item.count.saturating_sub(1).max(1) as f64
            }),
            // Where the number a repetition of `each:` stands for lies in the range.
            "each" => self.each,
            // How often the part up to the value fits into the whole range.
            "whole" => fraction("value").map(turned),
            // The range in whole units, and how far into it the value lies.
            "units" => Some((high - low).max(0.0).round()),
            // One whole unit as a share of the range.
            "unit" => {
                let units = (high - low).max(0.0).round();
                Some(if units > 0.0 { 1.0 / units } else { 0.0 })
            }
            "level" => self.raw("value").map(|value| value - low),
            // How often the part that another number tells fits into the range.
            _ => {
                if let Some(part) = name.strip_prefix("whole-") {
                    self.computed(part)?.map(turned)
                } else if let Some((whole, parts)) = name.rsplit_once('/') {
                    // One number in as many parts as another tells.
                    self.computed(whole)?
                        .zip(self.computed(parts)?.filter(|parts| *parts != 0.0))
                        .map(|(whole, parts)| whole / parts)
                } else if let Some(number) = name.strip_prefix("item:") {
                    // `item:depth`: a number of the control in this repetition of a slot.
                    self.item
                        .and_then(|item| self.items.get(item.index))
                        .map(|inner| inner.number(number))
                } else {
                    self.stated(name)?
                }
            }
        })
    }

    /// A number in its own unit: a coordinate of the color that the app chose, or what the app or
    /// the look states under the name.
    pub(super) fn stated(&self, name: &str) -> Result<Option<f64>, String> {
        let of_color = self
            .author_color()?
            .and_then(|(color, opacity)| match name {
                "opacity" => Some(opacity),
                _ => color.coordinate(name),
            });
        Ok(of_color.or_else(|| self.raw(name)))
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

    /// The color that the app chose, and its opacity.
    fn author_color(&self) -> Result<Option<(Hsv, f64)>, String> {
        let Some(V::Color { value, .. }) = self.author(P::AccentColor) else {
            return Ok(None);
        };
        let value = color(&value, self)?;
        Ok(Some((Hsv::of(&value), channels(&value)[3] / 255.0)))
    }

    /// A number as the app states it, or as the platform assumes it.
    pub(super) fn raw(&self, name: &str) -> Option<f64> {
        let stated = self.control.numbers.get(name);
        stated.or_else(|| self.look.defaults.get(name)).copied()
    }
}

/// How often a share fits into the whole: never, when there is none of it.
fn turned(share: f64) -> f64 {
    if share > 0.0 { 1.0 / share } else { 0.0 }
}
