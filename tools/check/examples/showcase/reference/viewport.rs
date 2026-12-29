//! Decide from page facts whether an original screen is complete and visible.
use serde::Deserialize;

/// Runs in the page and only transfers its state. Rust makes every decision.
pub(super) const FACTS: &str = r#"(() => {
  if (document.readyState !== "complete" || document.fonts.status !== "loaded" || !document.body)
    return null;
  const box = (element) => {
    const { left, top, right, bottom, width, height } = element.getBoundingClientRect();
    return { left, top, right, bottom, width, height };
  };
  return {
    href: location.href,
    width: innerWidth,
    height: innerHeight,
    text: document.body.innerText.trim().length,
    charts: Array.from(document.body.querySelectorAll("canvas"), box),
    elements: Array.from(document.body.querySelectorAll("*"), (element) => ({
      area: box(element),
      shown: element.checkVisibility({ opacityProperty: true, visibilityProperty: true }),
      position: getComputedStyle(element).position,
      busy: element.matches("[aria-busy=true], [role=progressbar]"),
      blank: !element.textContent?.trim(),
      progress: !!element.querySelector("progress, [role=progressbar], svg animate"),
      missing: element instanceof HTMLImageElement && !element.naturalWidth,
    })),
  };
})()"#;

pub(super) const SHOW_CHART: &str =
    r#"document.querySelector("canvas")?.scrollIntoView({block:"center",behavior:"instant"})"#;

#[derive(Clone, Deserialize)]
struct Area {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    width: f64,
    height: f64,
}

#[derive(Clone, Deserialize)]
struct Element {
    area: Area,
    shown: bool,
    position: String,
    busy: bool,
    blank: bool,
    progress: bool,
    missing: bool,
}

#[derive(Clone, Deserialize)]
pub(super) struct Facts {
    href: String,
    width: f64,
    height: f64,
    text: u64,
    charts: Vec<Area>,
    elements: Vec<Element>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sample {
    pub(super) href: String,
    pub(super) nodes: usize,
    pub(super) visible: usize,
    pub(super) broken: usize,
    text: u64,
}

impl Sample {
    pub(super) fn has_content(&self) -> bool {
        self.nodes >= 10 && self.visible >= 3 && self.text > 0
    }
}

impl Facts {
    fn chart(&self, count: u32) -> Option<&Area> {
        self.charts.first().filter(|area| {
            self.charts.len() == count as usize && area.width > 0.0 && area.height > 0.0
        })
    }

    fn contains(&self, area: &Area) -> bool {
        area.top >= 0.0 && area.bottom <= self.height
    }

    pub(super) fn shows_charts(&self, count: u32) -> bool {
        self.chart(count).is_some_and(|area| self.contains(area))
    }

    pub(super) fn needs_scroll(&self, count: u32) -> bool {
        self.chart(count).is_some_and(|area| !self.contains(area))
    }

    fn sees(&self, element: &Element) -> bool {
        let area = &element.area;
        area.width > 0.0
            && area.height > 0.0
            && area.left < self.width
            && area.top < self.height
            && area.right > 0.0
            && area.bottom > 0.0
            && element.shown
    }

    /// A spinner can conceal an already-mounted application without changing its node count.
    fn conceals(&self, element: &Element) -> bool {
        element.area.width >= self.width
            && element.area.height >= self.height
            && element.position == "fixed"
            && (element.busy || (element.blank && element.progress))
    }

    /// `None` while a loading screen covers the page.
    pub(super) fn sample(&self) -> Option<Sample> {
        let visible: Vec<_> = self.elements.iter().filter(|e| self.sees(e)).collect();
        if visible.iter().any(|element| self.conceals(element)) {
            return None;
        }
        Some(Sample {
            href: self.href.clone(),
            nodes: self.elements.len(),
            visible: visible.len(),
            broken: visible.iter().filter(|element| element.missing).count(),
            text: self.text,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Area, Element, Facts};

    fn area(left: f64, top: f64, width: f64, height: f64) -> Area {
        Area {
            left,
            top,
            right: left + width,
            bottom: top + height,
            width,
            height,
        }
    }

    fn element(area: Area) -> Element {
        Element {
            area,
            shown: true,
            position: "static".into(),
            busy: false,
            blank: false,
            progress: false,
            missing: false,
        }
    }

    fn facts(elements: Vec<Element>) -> Facts {
        Facts {
            href: "http://127.0.0.1/".into(),
            width: 390.0,
            height: 844.0,
            text: 1,
            charts: Vec::new(),
            elements,
        }
    }

    #[test]
    fn only_painted_elements_inside_the_screen_count() {
        let mut hidden = element(area(0.0, 0.0, 10.0, 10.0));
        hidden.shown = false;
        let mut missing = element(area(380.0, 834.0, 100.0, 100.0));
        missing.missing = true;
        let mut below = element(area(0.0, 844.0, 10.0, 10.0));
        below.missing = true;
        let sample = facts(vec![
            hidden,
            missing,
            below,
            element(area(-10.0, 0.0, 10.0, 10.0)),
            element(area(0.0, 0.0, 0.0, 10.0)),
        ])
        .sample()
        .expect("sample");
        assert_eq!((sample.nodes, sample.visible, sample.broken), (5, 1, 1));
        assert!(!sample.has_content());
    }

    #[test]
    fn a_full_screen_loading_layer_has_no_sample() {
        let cover = |change: fn(&mut Element)| {
            let mut layer = element(area(0.0, 0.0, 390.0, 844.0));
            layer.position = "fixed".into();
            change(&mut layer);
            facts(vec![layer]).sample().is_none()
        };
        assert!(cover(|e| e.busy = true));
        assert!(cover(|e| (e.blank, e.progress) = (true, true)));
        assert!(!cover(|_| ()));
        assert!(!cover(|e| e.progress = true));
        assert!(!cover(|e| (e.busy, e.position) = (true, "absolute".into())));
        assert!(!cover(|e| (e.busy, e.area.height) = (true, 843.0)));
    }

    #[test]
    fn charts_must_be_complete_and_in_view() {
        let mut page = facts(Vec::new());
        assert!(!page.shows_charts(1) && !page.needs_scroll(1));
        page.charts = vec![area(0.0, 800.0, 100.0, 100.0)];
        assert!(!page.shows_charts(1) && page.needs_scroll(1));
        assert!(!page.shows_charts(2) && !page.needs_scroll(2));
        page.charts = vec![area(0.0, 744.0, 100.0, 100.0)];
        assert!(page.shows_charts(1));
        page.charts = vec![area(0.0, 0.0, 0.0, 100.0)];
        assert!(!page.shows_charts(1) && !page.needs_scroll(1));
    }
}
