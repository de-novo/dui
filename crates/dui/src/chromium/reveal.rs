//! Decides how a page is scrolled to load everything below the fold, and how much of it one image
//! can show. The page only scrolls and measures.

use super::full_page::{MAX_FULL_PAGE_HEIGHT, VIEWPORT_HEIGHT};
use serde_json::Value;

const MAX_STOPS: i64 = 12;
/// A document this much taller than the window still fits it.
const SLACK: i64 = 8;

/// Halves round up, as in `Math.round`.
fn rounded(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

fn number(reading: &Value, key: &str) -> f64 {
    reading[key].as_f64().unwrap_or_default()
}

/// The height of the document in a reading, never less than the window.
fn document(reading: &Value, viewport: i64) -> i64 {
    let tallest = number(reading, "documentHeight").max(number(reading, "bodyHeight"));
    (tallest.ceil() as i64).max(viewport)
}

/// One pass over a page from its top to its bottom, or to the longest image.
pub(super) struct Sweep {
    viewport: i64,
    initial: i64,
    tallest: i64,
    growths: u32,
    is_endless: bool,
}

/// How one image shows a page.
#[derive(Debug, PartialEq)]
pub(super) struct Plan {
    pub(super) viewport: u32,
    pub(super) height: u32,
    /// The page scrolls inside a fixed shell, so the window itself must grow.
    pub(super) expands_shell: bool,
    /// The page loads more content each time a visitor reaches its end.
    pub(super) is_endless: bool,
    pub(super) is_cut: bool,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            viewport: VIEWPORT_HEIGHT,
            height: VIEWPORT_HEIGHT,
            expands_shell: false,
            is_endless: false,
            is_cut: false,
        }
    }
}

impl Sweep {
    pub(super) fn new(reading: &Value) -> Self {
        let window = match number(reading, "innerHeight") {
            0. => VIEWPORT_HEIGHT.into(),
            height => height,
        };
        let viewport = rounded(window).max(1);
        let initial = document(reading, viewport);
        Self {
            viewport,
            initial,
            tallest: initial,
            growths: 0,
            is_endless: false,
        }
    }

    /// Where to stop on the way down. A page that fits its window needs no stop.
    pub(super) fn stops(&self) -> Vec<i64> {
        let end = self.initial.min(MAX_FULL_PAGE_HEIGHT.into());
        if end <= self.viewport + SLACK {
            return Vec::new();
        }
        let last = end - self.viewport;
        let most = last.div_euclid(MAX_STOPS) + i64::from(last % MAX_STOPS != 0);
        let step = rounded(self.viewport as f64 * 0.85).max(most);
        let mut stops: Vec<_> = (1..=MAX_STOPS)
            .map(|place| step * place)
            .take_while(|y| *y < last)
            .collect();
        if stops.len() < MAX_STOPS as usize {
            stops.push(last);
        }
        stops
    }

    /// Notes what the page measures at a stop. Returns whether it grows without an end.
    pub(super) fn grows_endlessly(&mut self, reading: &Value) -> bool {
        let limit = i64::from(MAX_FULL_PAGE_HEIGHT);
        let height = document(reading, self.viewport);
        let share = |part: f64| rounded(self.viewport as f64 * part);
        if height > self.tallest + share(0.4).max(200)
            && height > self.initial + share(0.6).max(400)
        {
            self.growths += 1;
            self.tallest = height;
        }
        self.is_endless = self.growths >= 2
            || height > self.initial + (self.viewport * 2).max(1600)
            || (self.initial <= limit && height > limit);
        self.is_endless
    }

    /// Whether the document fits its window, so that only a part of it can scroll.
    pub(super) fn fits(&self, reading: &Value) -> bool {
        document(reading, self.viewport) <= self.viewport + SLACK
    }

    /// The window height at which the largest scrolling part of a page shows all of its content.
    fn shell(&self, reading: &Value) -> i64 {
        let viewport = self.viewport as f64;
        let width = rounded(number(reading, "innerWidth")).max(1) as f64;
        reading["scrollers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|part| matches!(part["overflowY"].as_str(), Some("auto" | "scroll")))
            .filter(|part| {
                number(part, "clientHeight") >= viewport * 0.35
                    && number(part, "clientWidth") >= width * 0.4
                    && number(part, "scrollHeight") > number(part, "clientHeight") + 40.
            })
            .map(|part| number(part, "scrollHeight") - number(part, "clientHeight"))
            .map(|hidden| (viewport + hidden).ceil() as i64)
            .max()
            .unwrap_or(0)
    }

    /// `reading` has the final sizes, and the scrolling parts when the document fits its window.
    pub(super) fn plan(&self, reading: &Value) -> Plan {
        let limit = i64::from(MAX_FULL_PAGE_HEIGHT);
        // Content that only an endless page added belongs to no fixed image.
        let document = if self.is_endless {
            self.initial
        } else {
            document(reading, self.viewport)
        };
        let shell = self.shell(reading);
        let expands_shell = !self.is_endless && shell > document;
        let wanted = if expands_shell { shell } else { document };
        // A window can be taller than the limit. Its image never shows less than the window.
        let height = wanted.min(limit).max(self.viewport);
        Plan {
            viewport: u32::try_from(self.viewport).unwrap_or(VIEWPORT_HEIGHT),
            height: u32::try_from(height).unwrap_or(MAX_FULL_PAGE_HEIGHT),
            expands_shell,
            is_endless: self.is_endless,
            is_cut: self.is_endless || document > limit || (expands_shell && shell > limit),
        }
    }
}

#[cfg(test)]
#[path = "reveal/tests.rs"]
mod tests;
