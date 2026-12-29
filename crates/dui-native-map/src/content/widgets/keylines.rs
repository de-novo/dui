//! Keyline widths at rest. Rank candidate arrangements by both the
//! requested large width and the platform's order of preference.
use crate::foundation::number::six_decimals;

#[derive(Clone, Copy, Debug)]
pub enum Form {
    Browsed,
    Centered,
    Uncontained,
}

#[derive(Clone, Copy, Debug)]
pub struct Space {
    pub room: f64,
    pub gap: f64,
    pub wish: f64,
    pub least: f64,
    pub most: f64,
    pub count: usize,
    pub current: usize,
    pub padding: [f64; 2],
}

pub struct Row {
    pub first: usize,
    pub lengths: Vec<f64>,
    pub whole: f64,
    pub end: bool,
    pub padding: [f64; 2],
}

#[derive(Clone, Copy)]
struct Fit {
    large: usize,
    medium: usize,
    small: usize,
    widths: [f64; 3],
    before: usize,
}

impl Fit {
    fn ordered(self) -> bool {
        let [large, medium, small] = self.widths;
        self.small == 0
            || if self.medium == 0 {
                large > small
            } else {
                large > medium && medium > small
            }
    }

    fn total(self) -> usize {
        self.large + self.medium + self.small
    }
}

impl Space {
    fn fit(&self, large: usize, medium: usize, small: usize, wish: f64, middle: f64) -> Fit {
        let (l, m, s) = (large as f64, medium as f64, small as f64);
        let free = self.room - (l + m + s - 1.) * self.gap;
        let narrow = if small == 0 {
            0.
        } else {
            ((free - l * wish - m * middle) / s)
                .max(self.least)
                .min(self.most)
        };
        let wide = (free - (s + m / 2.) * narrow) / (l + m / 2.);
        let mid = (wide + narrow) / 2.;
        // Medium items can give at most one tenth of their width.
        let missing = (wish - wide) * l;
        let given = if medium == 0 {
            0.
        } else {
            missing.signum() * missing.abs().min(mid * 0.1 * m)
        };
        Fit {
            large,
            medium,
            small,
            before: 0,
            widths: [
                wide + given / l,
                if medium == 0 { 0. } else { mid - given / m },
                narrow,
            ],
        }
    }

    fn closest(
        &self,
        minimum: f64,
        wish: f64,
        mid: f64,
        mediums: &[usize],
        small: usize,
    ) -> Option<Fit> {
        let high = (self.room / wish).ceil() as usize;
        let low = minimum.floor().max(1.) as usize;
        let mut best = None;
        // Widths that imply more items than a representable view list are invalid.
        if high > u32::MAX as usize || high.saturating_sub(low) > u16::MAX as usize {
            return None;
        }
        let mut rank = 0.;
        for large in (low..=high).rev() {
            for &medium in mediums {
                rank += 1.;
                let fit = self.fit(large, medium, small, wish, mid);
                let cost = if fit.ordered() {
                    (wish - fit.widths[0]).abs() * rank
                } else {
                    f64::INFINITY
                };
                if best.is_none_or(|(prior, _)| cost < prior) {
                    best = Some((cost, fit))
                }
            }
        }
        best.map(|(_, fit)| fit)
    }

    fn arrangement(&self, form: Form) -> Option<Fit> {
        let wish = self.wish.min(self.room);
        if wish <= 0. || self.room <= 0. {
            return None;
        }
        match form {
            Form::Browsed => {
                let mid = (wish + (wish / 3.).max(self.least).min(self.most)) / 2.;
                let small = usize::from(self.room >= self.least * 2.);
                let low = (self.room - mid - self.most * small as f64) / wish;
                let fit = self.closest(low, wish, mid, &[1, 0], small)?;
                if fit.total() <= self.count {
                    return Some(fit);
                }
                self.closest(
                    low,
                    wish,
                    mid,
                    &[fit.medium],
                    small.saturating_sub(fit.total() - self.count),
                )
            }
            Form::Centered => {
                let wanted = self.count.saturating_sub(1).min(2);
                let small = if self.room < self.least * (wanted as f64 + 1.25) {
                    0
                } else {
                    wanted
                };
                let mut fit = self.closest(
                    (self.room - self.least * small as f64) / wish,
                    wish,
                    0.,
                    &[0],
                    small,
                )?;
                if self.count >= 3 && self.count >= fit.total() {
                    fit.before = small / 2
                }
                Some(fit)
            }
            Form::Uncontained => {
                let whole = (self.wish + self.gap).min(self.room);
                if whole <= 0. {
                    return None;
                }
                let large = (self.room / whole).floor().max(1.) as usize;
                if large > u32::MAX as usize {
                    return None;
                }
                let left = self.room - large as f64 * whole;
                let cut = (left * 1.5).max(10.);
                let medium = if cut > whole * 0.85 {
                    (whole * 0.85).max(left * 1.2).min(whole)
                } else {
                    cut
                };
                Some(Fit {
                    large,
                    medium: usize::from(left > 0.),
                    small: 0,
                    before: 0,
                    widths: [whole, medium, 0.],
                })
            }
        }
    }

    pub fn resting(&self, form: Form) -> Option<Row> {
        let fit = self.arrangement(form)?;
        let at = self.current.min(self.count.saturating_sub(1));
        let others = fit.medium + fit.small;
        let after = self.count.saturating_sub(at + 1);
        let before = if self.count > fit.large && after <= others - fit.before {
            others - after
        } else {
            fit.before.min(at)
        };
        let end = self.count > fit.large && after == 0;
        let last = self.count.saturating_sub(fit.total());
        let first = if end {
            last
        } else {
            at.saturating_sub(before).min(last)
        };
        let padding = [
            if at == 0 { self.padding[0] } else { 0. },
            if end { self.padding[1] } else { 0. },
        ];
        let inset = (padding[0] + padding[1]) / fit.total() as f64;
        let [large, medium, small] = fit.widths;
        let other = |i| if i < fit.small { small } else { medium };
        let length = |i| {
            let width = if i < before {
                other(i)
            } else if i < before + fit.large {
                large
            } else {
                other(before + fit.total() - 1 - i)
            };
            six_decimals(width - inset)
        };
        Some(Row {
            first,
            end,
            padding,
            whole: six_decimals(large),
            lengths: (0..fit.total().min(self.count - first))
                .map(length)
                .collect(),
        })
    }
}
