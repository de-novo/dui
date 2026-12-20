use super::{Pos, Rect, Viewer, ui::Palette};
use dui_layout::BoxNode;
use gpui::*;
use serde_json::json;

pub fn bounds(node: &BoxNode) -> Rect {
    Rect {
        origin: point(px(node.x as f32), px(node.y as f32)),
        size: size(px(node.width as f32), px(node.height as f32)),
    }
}

pub fn hit(node: &BoxNode, at: Pos) -> Option<&BoxNode> {
    node.children
        .iter()
        .rev()
        .find_map(|c| hit(c, at))
        .or_else(|| bounds(node).contains(&at).then_some(node))
}

pub fn find<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
    if node.id == id {
        Some(node)
    } else {
        node.children.iter().find_map(|child| find(child, id))
    }
}

fn edge(from: Rect, to: Rect, ink: u32, window: &mut Window) {
    let (a, b, sign) = if from.origin.y == to.origin.y {
        if from.origin.x < to.origin.x {
            (from.right_center(), to.left_center(), 1.)
        } else {
            (from.left_center(), to.right_center(), -1.)
        }
    } else {
        (from.right_center(), to.left_center(), 1.)
    };
    let mut line = PathBuilder::stroke(px(1.5));
    line.move_to(a);
    if a.y != b.y {
        let gap = (from.size.width * 0.16).min(px(20.));
        let lane = from.top() - px(4.);
        line.line_to(a + point(gap, px(0.)));
        line.line_to(point(a.x + gap, lane));
        line.line_to(point(b.x - gap, lane));
        line.line_to(b - point(gap, px(0.)));
    }
    line.line_to(b);
    line.move_to(b - point(px(5. * sign), px(4.)));
    line.line_to(b);
    line.line_to(b - point(px(5. * sign), px(-4.)));
    if let Ok(path) = line.build() {
        window.paint_path(path, rgb(ink));
    }
}

fn caption(text: &str, rect: Rect, ink: u32, window: &mut Window, cx: &mut App) {
    let run = TextRun {
        len: text.len(),
        font: font(if cfg!(target_family = "wasm") {
            "Roboto"
        } else {
            ".SystemUIFont"
        }),
        color: rgb(ink).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(text.to_owned().into(), px(12.), &[run], None);
    let origin = point(rect.center().x - line.width * 0.5, rect.bottom() + px(3.));
    let _ = line.paint(origin, px(16.), TextAlign::Left, None, window, cx);
}

impl Viewer {
    fn selection(&self) -> Option<serde_json::Value> {
        let card = &self.archive.cards[self.selected?];
        let mut source = card.source.clone();
        let mut text = String::new();
        if let Ok(frame) = &card.frame {
            let root = &frame.layout.tree.root;
            let node = self
                .node
                .as_ref()
                .and_then(|id| find(root, id))
                .unwrap_or(root);
            if let Some(loc) = frame
                .context
                .nodes
                .get(&node.id)
                .and_then(|n| super::archive::location(&n["location"]))
            {
                source = loc;
            }
            for fragment in node.text_lines.iter().filter(|f| !f.list_marker) {
                text.push_str(&fragment.text);
            }
        }
        Some(
            json!({"name":card.name,"source":source,"text":text,"error":card.frame.as_ref().err()}),
        )
    }

    pub(super) fn paint(&self, window: &mut Window, cx: &mut App) {
        let colors = Palette::new(self.dark());
        let mut rects = vec![None; self.archive.cards.len()];
        for (pos, &id) in self.visible.iter().enumerate() {
            rects[id] = Some(self.camera.rect(pos, self.viewport()));
        }
        let mut painted = 0;
        let mut unresolved = 0;
        let mut unrenderable = 0;
        window.with_content_mask(Some(ContentMask { bounds: self.area }), |window| {
            for &(a, b) in &self.archive.edges {
                if let (Some(from), Some(to)) = (rects[a], rects[b]) {
                    edge(from, to, colors.link, window);
                }
            }
            for (i, rect) in rects.iter().enumerate() {
                let Some(rect) = *rect else {
                    continue;
                };
                if !rect.dilate(px(20.)).intersects(&self.area) {
                    continue;
                }
                let card = &self.archive.cards[i];
                let active = self.selected == Some(i);
                let border = if active { colors.accent } else { colors.border };
                window.paint_quad(fill(
                    rect.dilate(px(if active { 2. } else { 1. })),
                    rgb(border),
                ));
                match &card.frame {
                    Ok(frame) => {
                        painted += 1;
                        unresolved += frame.report.unresolved.len();
                        unrenderable += frame.report.unrenderable.len();
                        window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                            window.paint_quad(fill(rect, crate::hsla(frame.background)));
                            crate::shared::paint_card(
                                &frame.layout,
                                &frame.context,
                                &frame.env,
                                rect.origin,
                                self.camera.zoom,
                                window,
                                cx,
                            );
                            if active
                                && let Some(id) = &self.node
                                && let Some(node) = find(&frame.layout.tree.root, id)
                            {
                                let local = bounds(node);
                                let outline_rect = Rect {
                                    origin: rect.origin + local.origin * self.camera.zoom,
                                    size: size(
                                        local.size.width * self.camera.zoom,
                                        local.size.height * self.camera.zoom,
                                    ),
                                };
                                window.paint_quad(outline(
                                    outline_rect,
                                    rgb(colors.accent),
                                    BorderStyle::Solid,
                                ));
                            }
                        });
                    }
                    Err(_) => {
                        unrenderable += 1;
                        window.paint_quad(fill(rect, rgb(colors.muted)));
                    }
                }
                let text = if card.frame.is_err() {
                    "Unrenderable"
                } else {
                    &card.route
                };
                let short = text
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(text);
                let max = ((self.camera.pitch - 8.) / 7.) as usize;
                let label = if text.chars().count() <= max {
                    text
                } else {
                    short
                };
                if max >= 3 && self.camera.label_band >= 15. {
                    let compact = if label.chars().count() > max {
                        format!("{}…", label.chars().take(max - 1).collect::<String>())
                    } else {
                        label.into()
                    };
                    caption(&compact, rect, colors.text, window, cx);
                }
            }
        });
        let probe = self
            .archive
            .cards
            .iter()
            .find_map(|card| card.frame.as_ref().ok())
            .map(|f| &f.layout);
        (self.status)(json!({
            "selection":self.selection(),"probeMissing":probe.map(|p| p.probe_missing),
            "missingByProbe":probe.map(|p| &p.missing_by_probe),
            "ready":self.error.is_none(),"error":self.error,"renderer":"gpui","layoutMode":"shared",
            "width":f32::from(window.viewport_size().width),"height":f32::from(window.viewport_size().height),
            "cards":self.archive.cards.len(),"painted":painted,"visible":self.visible.len(),"edges":self.archive.edges.len(),
            "unresolved":unresolved,"unrenderable":unrenderable,
            "theme":self.env.color_scheme,"viewport":[self.env.width,self.env.height],"zoom":self.camera.zoom,
            "pan":[f32::from(self.camera.origin.x),f32::from(self.camera.origin.y)],
            "selected":self.selected,"node":self.node,"filter":self.filter,
            "slots":self.selected.map(|i|self.archive.cards[i].choices.iter().map(|s|&s.current).collect::<Vec<_>>())
        }));
    }
}
