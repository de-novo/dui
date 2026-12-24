//! How wide the text of a block is at the sizes it may be fitted to.
//!
//! The advances of a font do not always grow evenly with its size: the system fonts of Apple
//! set small text wider. So the text is measured at the sizes that are tried, not only at the
//! size of its style.

use super::{scale_font, scales, spacing};
use crate::{
    engine::{
        inline::items::{InlineSegment, InlineToken},
        shared_style::SharedStyle,
    },
    measure::TextMeasurer,
};
use std::collections::BTreeMap;

/// Two widths that differ by less than this part are the same.
const EVEN: f64 = 1e-6;

/// The width of a text at every sample of the scale, as a part of its own width.
type Curve = Vec<f64>;

/// The texts of one style.
#[derive(Clone, Debug)]
struct Styled {
    style: SharedStyle,
    texts: BTreeMap<String, Curve>,
    /// All texts of the style together, for the parts that a line breaks a word into.
    together: Curve,
}

/// The widths of the texts whose advances do not grow evenly with the font size.
#[derive(Clone, Debug, Default)]
pub(super) struct Advances {
    /// The scales that the text is measured at, from the smallest.
    samples: Vec<f64>,
    styles: Vec<Styled>,
}

/// The advance of a text without the spacing of its letters and words, which keeps its size.
fn advance(part: &InlineSegment, by: f64, measurer: &mut dyn TextMeasurer) -> f64 {
    let mut style = (*part.style).clone();
    scale_font(&mut style.font, by);
    measurer.measure(&part.text, &style, None).width - spacing(part)
}

impl Advances {
    /// Measure the texts of `tokens` at every one of `samples`.
    pub fn measure(
        samples: &[f64],
        tokens: &[InlineToken],
        measurer: &mut dyn TextMeasurer,
    ) -> Self {
        let mut all = Self {
            samples: samples.to_vec(),
            styles: Vec::new(),
        };
        let (Some(least), Some(most)) = (samples.first(), samples.last()) else {
            return all;
        };
        let ends = [*least, f64::midpoint(*least, *most), *most];
        // The widths of the texts of each style together, at the size of the style first.
        let mut sums: Vec<(f64, Curve)> = Vec::new();
        for token in tokens {
            for part in token.segments.iter().filter(|part| scales(token, part)) {
                let index = all.of(&part.style).unwrap_or_else(|| {
                    all.styles.push(Styled {
                        style: part.style.clone(),
                        texts: BTreeMap::new(),
                        together: Vec::new(),
                    });
                    sums.push((0.0, vec![0.0; samples.len()]));
                    all.styles.len() - 1
                });
                if all.styles[index].texts.contains_key(&part.text) {
                    continue;
                }
                let own = advance(part, 1.0, measurer);
                let mut at = |by: f64| advance(part, by, measurer);
                // A font that is even at three sizes is even at all of them.
                let even = own <= 0.0
                    || ends
                        .iter()
                        .all(|by| (at(*by) - own * by).abs() <= own * by * EVEN);
                let curve: Curve = if even {
                    samples.to_vec()
                } else {
                    samples.iter().map(|by| at(*by) / own).collect()
                };
                let (sum, sum_at) = &mut sums[index];
                *sum += own.max(0.0);
                for (sum, by) in sum_at.iter_mut().zip(&curve) {
                    *sum += by * own.max(0.0);
                }
                all.styles[index].texts.insert(part.text.clone(), curve);
            }
        }
        for (styled, (own, widths)) in all.styles.iter_mut().zip(sums) {
            styled.together = if own > 0.0 {
                widths.iter().map(|width| width / own).collect()
            } else {
                samples.to_vec()
            };
        }
        all
    }

    fn of(&self, style: &SharedStyle) -> Option<usize> {
        self.styles.iter().position(|known| known.style == *style)
    }

    /// How much wider `part` gets at a font size that is `by` times its own.
    pub fn growth(&self, part: &InlineSegment, by: f64) -> f64 {
        let Some(styled) = self.of(&part.style).map(|index| &self.styles[index]) else {
            return by;
        };
        let curve = styled.texts.get(&part.text).unwrap_or(&styled.together);
        let above = self.samples.partition_point(|sample| *sample < by);
        let known = |index: usize| Some((*self.samples.get(index)?, *curve.get(index)?));
        match (above.checked_sub(1).and_then(known), known(above)) {
            // Outside the measured sizes the advances are even.
            (None, Some((at, width))) | (Some((at, width)), None) => width * by / at,
            (Some((low, narrow)), Some((high, wide))) => {
                narrow + (wide - narrow) * (by - low) / (high - low)
            }
            (None, None) => by,
        }
    }
}
