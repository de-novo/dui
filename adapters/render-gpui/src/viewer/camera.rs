use gpui::{Bounds, Pixels, Point, Size, point, px, size};

pub type Rect = Bounds<Pixels>;
pub type Pos = Point<Pixels>;

#[derive(Clone, Copy, Default)]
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
        let height = f32::from(area.size.height).max(1.);
        let w = f32::from(viewport.width);
        let h = f32::from(viewport.height);
        let count = count.max(1);
        let mut best = Self::default();
        let mut best_score = 0.;
        // Try every row break. Reserve a fixed label band for small overviews.
        for cols in 1..=count {
            let rows = count.div_ceil(cols) as f32;
            let across = cols as f32;
            let scale = ((width - 24.) / (w * across * 1.32))
                .min((height - 16. - rows * 20.) / (h * rows * 1.06))
                .min(1.);
            // Prefer intact sequences of linked screens when the resulting
            // cards are still at least 70% of the largest possible size.
            let cuts_link = (cols..count)
                .step_by(cols)
                .any(|i| linked.get(i - 1) == Some(&true));
            let score = if cuts_link { scale * 0.7 } else { scale };
            if score > best_score {
                best_score = score;
                let pitch = ((width - 24.) / across).min(w * scale * 2.5);
                best = Self {
                    zoom: scale,
                    columns: cols,
                    pitch,
                    fitted: true,
                    label_band: 20.,
                    origin: area.center()
                        - point(
                            px((w * scale + (across - 1.) * pitch) / 2.),
                            px((h * scale * rows * 1.06 + 20. * rows) / 2.),
                        ),
                };
            }
        }
        if best.columns == 0 {
            return Self {
                zoom: 0.01,
                columns: count,
                pitch: w * 0.0132,
                origin: area.origin,
                fitted: true,
                label_band: 20.,
            };
        }
        best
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
