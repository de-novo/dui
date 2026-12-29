use gpui::{Bounds, Pixels, Point, Size, point, px, size};

pub type Rect = Bounds<Pixels>;
pub type Pos = Point<Pixels>;

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Camera {
    pub zoom: f32,
    pub origin: Pos,
    pub columns: usize,
    pub fitted: bool,
    pub label_band: f32,
    pub pitch: f32,
}

impl Camera {
    pub fn fit(area: Rect, viewport: Size<Pixels>, count: usize, linked: &[bool]) -> Self {
        let width = f32::from(area.size.width).max(1.);
        let count = count.max(1);
        let mut best = Self::default();
        let mut best_score = 0.;
        // Try every row break. Reserve a fixed label band for small overviews.
        for cols in 1..=count {
            let Some(grid) = Self::grid(area, viewport, count, cols, 32.) else {
                continue;
            };
            let scale = grid.zoom;
            // Prefer intact sequences of linked screens when the resulting
            // cards are still at least 70% of the largest possible size.
            let cuts_link = (cols..count)
                .step_by(cols)
                .any(|i| linked.get(i - 1) == Some(&true));
            let score = if cuts_link && width >= 360. {
                scale * 0.7
            } else {
                scale
            };
            if score > best_score {
                best_score = score;
                best = grid;
            }
        }
        if best.columns == 0 {
            return Self {
                zoom: 0.01,
                columns: count,
                pitch: f32::from(viewport.width) * 0.0132,
                origin: area.origin,
                fitted: true,
                label_band: 32.,
            };
        }
        best
    }

    /// The camera that shows `count` cards in so many columns.
    pub fn with_columns(area: Rect, viewport: Size<Pixels>, count: usize, columns: usize) -> Self {
        // A followed map can keep its original column long after a fixed
        // caption would consume the whole row. Scale the band down with it
        // like manual zoom does. The painter omits captions below 23 px.
        let columns = columns.max(1);
        let rows = count.max(1).div_ceil(columns) as f32;
        let height = f32::from(area.size.height) - 16.;
        let label_band = (height / rows * 0.5).min(32.);
        Self::grid(area, viewport, count, columns, label_band)
            .unwrap_or_else(|| Self::fit(area, viewport, count, &[]))
    }

    fn grid(
        area: Rect,
        viewport: Size<Pixels>,
        count: usize,
        columns: usize,
        label_band: f32,
    ) -> Option<Self> {
        let width = f32::from(area.size.width) - 24.;
        let height = f32::from(area.size.height) - 16.;
        let w = f32::from(viewport.width);
        let h = f32::from(viewport.height);
        let rows = count.max(1).div_ceil(columns) as f32;
        let across = columns as f32;
        let scale = (width / (w * across * 1.32))
            .min((height - rows * label_band) / (h * rows * 1.06))
            .min(1.);
        if scale <= 0. || !scale.is_finite() {
            return None;
        }
        let pitch = (width / across).min(w * scale * 2.5);
        Some(Self {
            zoom: scale,
            columns,
            pitch,
            fitted: true,
            label_band,
            origin: area.center()
                - point(
                    px((w * scale + (across - 1.) * pitch) / 2.),
                    px((h * scale * rows * 1.06 + label_band * rows) / 2.),
                ),
        })
    }

    // A wider map can make a smaller, unbroken sequence win the link score.
    // Keep the previous grid centered when it still fits at a larger scale.
    pub fn retain_larger_fit(&mut self, previous: Self, old: Rect, new: Rect) {
        if previous.fitted
            && new.size.width >= old.size.width
            && new.size.height >= old.size.height
            && previous.zoom > self.zoom
        {
            *self = previous;
            self.origin += new.center() - old.center();
        }
    }

    // A selected screen needs only its own frame and label, not the gutters
    // reserved for links in a fitted multi-screen overview.
    pub fn focus_zoom(area: Rect, viewport: Size<Pixels>) -> f32 {
        ((f32::from(area.size.width) - 24.) / f32::from(viewport.width))
            .min((f32::from(area.size.height) - 44.) / f32::from(viewport.height))
            .clamp(0.005, 1.)
    }

    pub fn rect(&self, i: usize, viewport: Size<Pixels>) -> Rect {
        let w = viewport.width * self.zoom;
        let h = viewport.height * self.zoom;
        // An unfitted camera has no columns yet; treat it as one column.
        let columns = self.columns.max(1);
        Rect {
            origin: self.origin
                + point(
                    px(self.pitch) * (i % columns) as f32,
                    (h * 1.06 + px(self.label_band)) * (i / columns) as f32,
                ),
            size: size(w, h),
        }
    }

    /// Grow only the focused card and move later rows below its extra content.
    pub fn focused_rect(
        &self,
        pos: usize,
        viewport: Size<Pixels>,
        selected: usize,
        height: Pixels,
    ) -> Rect {
        let mut rect = self.rect(pos, viewport);
        let extra = (height - viewport.height).max(px(0.)) * self.zoom;
        if pos == selected {
            rect.size.height += extra;
        } else if pos / self.columns.max(1) > selected / self.columns.max(1) {
            rect.origin.y += extra;
        }
        rect
    }

    /// The card shell and its label share the same bounds for paint and picking.
    pub fn frame(&self, rect: Rect) -> Rect {
        let pad = ((self.pitch - f32::from(rect.size.width)) * 0.18)
            .clamp(1., 7.)
            .min(self.label_band * 0.2);
        let mut outer = rect.dilate(px(pad));
        if self.label_band >= 23. && rect.size.width >= px(38.) {
            outer.size.height += px(21.);
        }
        outer
    }

    pub fn zoom_at(&mut self, anchor: Pos, factor: f32) {
        let next = (self.zoom * factor).clamp(0.005, 4.);
        self.origin = anchor - (anchor - self.origin) * (next / self.zoom);
        self.pitch *= next / self.zoom;
        self.label_band *= next / self.zoom;
        self.zoom = next;
        self.fitted = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn phone_focus_reserves_the_caption_but_no_neighbor_gutters() {
        let viewport = size(px(390.), px(844.));
        let area = Rect {
            origin: point(px(0.), px(56.)),
            size: size(px(390.), px(728.)),
        };
        let zoom = Camera::focus_zoom(area, viewport);
        assert!(zoom > 0.8);
        assert!(viewport.height * zoom + px(44.) <= area.size.height);
        let camera = Camera {
            zoom,
            pitch: 420.,
            label_band: 32.,
            columns: 1,
            ..Camera::default()
        };
        let model = camera.rect(0, viewport);
        let label = model.bottom_center() + point(px(0.), px(12.));
        assert!(!model.contains(&label));
        assert!(camera.frame(model).contains(&label));
    }

    #[test]
    fn collapsing_rail_keeps_ten_linked_cards_at_least_as_large() {
        let viewport = size(px(1440.), px(920.));
        let area = |width| Rect {
            origin: point(px(1440. - width), px(56.)),
            size: size(px(width), px(854.)),
        };
        let links: Vec<_> = (1..10).map(|i| i != 5).collect();
        let old = area(1170.);
        let new = area(1314.);
        let before = Camera::fit(old, viewport, 10, &links);
        let mut after = Camera::fit(new, viewport, 10, &links);
        assert!(after.zoom < before.zoom);
        after.retain_larger_fit(before, old, new);
        assert_eq!(after.columns, before.columns);
        assert_eq!(after.zoom, before.zoom);
        for i in 0..10 {
            let frame = after.frame(after.rect(i, viewport));
            assert!(new.contains(&frame.origin) && new.contains(&frame.bottom_right()));
        }
    }

    #[test]
    fn a_screen_that_comes_into_a_free_place_of_the_grid_moves_no_other_one() {
        let viewport = size(px(1440.), px(920.));
        let area = Rect {
            origin: point(px(270.), px(56.)),
            size: size(px(1170.), px(854.)),
        };
        let before = Camera::fit(area, viewport, 10, &[]);
        let free = before.columns * 10_usize.div_ceil(before.columns);
        assert!(free > 10);
        let after = Camera::with_columns(area, viewport, free, before.columns);
        for place in 0..10 {
            assert_eq!(after.rect(place, viewport), before.rect(place, viewport));
        }
        // One more row makes all cards smaller and leaves them in their columns.
        let more = Camera::with_columns(area, viewport, free + 1, before.columns);
        assert_eq!(more.columns, before.columns);
        let last = more.frame(more.rect(free, viewport));
        assert!(area.contains(&last.origin) && area.contains(&last.bottom_right()));
    }

    #[test]
    fn a_followed_column_can_grow_beyond_the_height_of_its_captions() {
        for (width, height) in [(268., 778.), (1170., 854.)] {
            let area = Rect {
                origin: point(px(114.), px(56.)),
                size: size(px(width), px(height)),
            };
            for viewport in [size(px(390.), px(844.)), size(px(1440.), px(920.))] {
                let initial = Camera::fit(area, viewport, 1, &[]);
                assert_eq!(initial.columns, 1);
                let mut camera = Camera::with_columns(area, viewport, 30, initial.columns);
                assert_eq!(camera.columns, initial.columns);
                assert!(camera.zoom > 0. && camera.zoom.is_finite());
                assert!(camera.pitch > 0.);
                for i in 0..30 {
                    let rect = camera.rect(i, viewport);
                    assert!(rect.size.width > px(0.) && rect.size.height > px(0.));
                    let frame = camera.frame(rect);
                    assert!(area.contains(&frame.origin) && area.contains(&frame.bottom_right()));
                    if i > 0 {
                        assert!(camera.frame(camera.rect(i - 1, viewport)).bottom() < frame.top());
                    }
                }
                let anchor = camera.rect(16, viewport).center();
                camera.zoom_at(anchor, 1.5);
                let drift = camera.rect(16, viewport).center() - anchor;
                assert!(drift.x.abs() < px(0.01) && drift.y.abs() < px(0.01));
            }
        }
    }

    #[test]
    fn a_map_area_smaller_than_the_gutters_still_has_a_usable_zoom() {
        let area = Rect {
            origin: point(px(0.), px(0.)),
            size: size(px(1.), px(1.)),
        };
        let viewport = size(px(390.), px(844.));
        let camera = Camera::with_columns(area, viewport, 30, 1);
        assert!(camera.zoom > 0. && camera.zoom.is_finite());
        assert!(camera.rect(29, viewport).size.height > px(0.));
    }

    #[test]
    fn tall_focus_keeps_its_top_and_moves_the_next_row_below_the_caption() {
        let camera = Camera {
            columns: 2,
            zoom: 0.8,
            pitch: 420.,
            label_band: 32.,
            ..Camera::default()
        };
        let viewport = size(px(390.), px(844.));
        let rect = |i| camera.focused_rect(i, viewport, 2, px(2220.));
        assert_eq!(rect(2).origin, camera.rect(2, viewport).origin);
        assert_eq!(rect(2).size.height, px(1776.));
        assert_eq!(rect(3), camera.rect(3, viewport));
        assert!(camera.frame(rect(2)).bottom() < camera.frame(rect(4)).top());
    }

    #[test]
    fn unfitted_camera_places_cards_without_panicking() {
        let camera = Camera::default();
        let r = camera.rect(3, size(px(390.), px(844.)));
        assert_eq!(r.origin.x, px(0.));
    }

    #[test]
    fn all_cards_fit_and_zoom_preserves_anchor() {
        for (w, h) in [(390., 724.), (1440., 800.)] {
            for (vw, vh) in [(390., 844.), (1440., 920.)] {
                let area = Rect {
                    origin: point(px(0.), px(60.)),
                    size: size(px(w), px(h)),
                };
                let viewport = size(px(vw), px(vh));
                let linked: Vec<_> = (1..40).map(|n| n % 5 != 0).collect();
                let mut camera = Camera::fit(area, viewport, 40, &linked);
                if vw == 390. {
                    assert_eq!(camera.columns % 5, 0);
                }
                for i in 0..40 {
                    let r = camera.rect(i, viewport);
                    assert!(area.contains(&r.origin) && area.contains(&r.bottom_right()));
                }
                let anchor = camera.rect(12, viewport).center();
                camera.zoom_at(anchor, 1.5);
                let drift = camera.rect(12, viewport).center() - anchor;
                assert!(drift.x.abs() < px(0.01) && drift.y.abs() < px(0.01));
            }
        }
    }
}
