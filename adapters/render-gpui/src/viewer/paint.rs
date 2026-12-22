use super::{Rect, Viewer, ui::Palette};
use dui_layout::BoxNode;
use dui_layout::transform::{Homography, map_point};
use gpui::*;
use serde_json::json;

pub fn bounds(node: &BoxNode) -> Rect {
    Rect {
        origin: point(px(node.x as f32), px(node.y as f32)),
        size: size(px(node.width as f32), px(node.height as f32)),
    }
}

/// The painted corners of the box `id`: its border box through the page matrix of the
/// nearest transform. `None` when a corner is behind the viewer.
fn painted_corners(root: &BoxNode, id: &str) -> Option<[(f64, f64); 4]> {
    fn walk<'a>(
        node: &'a BoxNode,
        id: &str,
        page: Option<&'a Homography>,
    ) -> Option<(&'a BoxNode, Option<&'a Homography>)> {
        let page = node.transform.as_ref().map(|t| &t.page).or(page);
        if node.id == id {
            return Some((node, page));
        }
        node.children.iter().find_map(|child| walk(child, id, page))
    }
    let (node, page) = walk(root, id, None)?;
    let (right, bottom) = (node.x + node.width, node.y + node.height);
    let mut corners = [
        (node.x, node.y),
        (right, node.y),
        (right, bottom),
        (node.x, bottom),
    ];
    if let Some(page) = page {
        for corner in &mut corners {
            *corner = map_point(page, corner.0, corner.1)?;
        }
    }
    Some(corners)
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

fn placeholder_label(text: &str, rect: Rect, ink: u32, window: &mut Window, cx: &mut App) {
    if rect.size.width < px(48.) || rect.size.height < px(28.) {
        return;
    }
    let font_size = (f32::from(rect.size.width) * 0.08).clamp(9., 13.);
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
        .shape_line(text.to_owned().into(), px(font_size), &[run], None);
    let origin = point(
        rect.center().x - line.width * 0.5,
        rect.center().y - px(font_size * 0.6),
    );
    let _ = line.paint(
        origin,
        px(font_size + 4.),
        TextAlign::Left,
        None,
        window,
        cx,
    );
}

impl Viewer {
    fn selection(&self) -> Option<serde_json::Value> {
        let card = &self.archive.cards[self.selected?];
        let mut source = self
            .comment_source
            .clone()
            .unwrap_or_else(|| card.source.clone());
        let mut text = String::new();
        if let Ok(frame) = &card.frame {
            let root = &frame.layout.tree.root;
            let node = self
                .node
                .as_ref()
                .and_then(|id| find(root, id))
                .unwrap_or(root);
            if self.comment_source.is_none()
                && let Some(loc) = frame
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
        Some(json!({
            "name": card.name,
            "route": card.route,
            "source": source,
            "text": text,
            "error": card.frame.as_ref().err(),
            "state": card.active_state_label(),
            "overlay": card.active_overlay_name()
        }))
    }

    pub(super) fn paint(&self, window: &mut Window, cx: &mut App) {
        crate::raster::release(window);
        let colors = Palette::new(self.dark());
        let mut rects = vec![None; self.archive.cards.len()];
        let rect_at = self.card_rects();
        for (pos, &id) in self.visible.iter().enumerate() {
            rects[id] = Some(rect_at(pos));
        }
        let mut painted = 0;
        let mut unresolved = 0;
        let mut unrenderable = 0;
        let canvas = Rect {
            origin: point(px(0.), px(0.)),
            size: window.viewport_size(),
        };
        window.with_content_mask(Some(ContentMask { bounds: canvas }), |window| {
            let dot = rgb(if self.dark() { 0x404040 } else { 0xcecece });
            let step = 20.;
            let mut y = f32::from(self.camera.origin.y).rem_euclid(step);
            while y < f32::from(canvas.size.height) {
                let mut x = f32::from(self.camera.origin.x).rem_euclid(step);
                while x < f32::from(canvas.size.width) {
                    window.paint_quad(fill(
                        Rect {
                            origin: point(px(x.floor()), px(y.floor())),
                            size: size(px(1.4), px(1.4)),
                        },
                        dot,
                    ));
                    x += step;
                }
                y += step;
            }
            for &(a, b) in &self.archive.edges {
                if let (Some(from), Some(to)) = (rects[a], rects[b]) {
                    edge(from, to, colors.link, window);
                }
            }
            for (i, rect) in rects.iter().enumerate() {
                let Some(rect) = *rect else {
                    continue;
                };
                if !self.camera.frame(rect).intersects(&canvas) {
                    continue;
                }
                let card = &self.archive.cards[i];
                let active = self.selected == Some(i);
                let border = if active { colors.accent } else { colors.border };
                let shell = self.camera.frame(rect);
                let radius = (rect.size.width * 0.05).min(px(9.));
                window.paint_drop_shadows(
                    shell,
                    radius.into(),
                    &[BoxShadow {
                        color: rgba(if self.dark() { 0x00000050 } else { 0x0000001c }).into(),
                        offset: point(px(0.), px(4.)),
                        blur_radius: px(10.),
                        spread_radius: px(0.),
                        inset: false,
                    }],
                );
                let surface = if self.dark() {
                    0x313131
                } else {
                    colors.surface
                };
                window.paint_quad(
                    fill(shell, rgb(surface))
                        .corner_radii(radius)
                        .border_widths(px(if active { 2. } else { 1. }))
                        .border_color(rgb(border)),
                );
                match &card.frame {
                    Ok(frame) => {
                        painted += 1;
                        unresolved += frame.report.unresolved.len();
                        unrenderable += frame.report.unrenderable.len();
                        window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                            window.paint_quad(fill(rect, crate::hsla(frame.background)));
                            let ((), failures) = crate::raster::collect(|| {
                                crate::shared::paint_card(
                                    &frame.layout,
                                    &frame.context,
                                    &frame.env,
                                    rect.origin,
                                    self.camera.zoom,
                                    frame.background,
                                    window,
                                    cx,
                                )
                            });
                            // Paint the static report cannot know about, such as an effect
                            // group the CPU raster refused, counts for the card too.
                            unrenderable += failures.len();
                            self.paint_failures
                                .borrow_mut()
                                .insert((self.generation, i), failures);
                            if active
                                && let Some(id) = &self.node
                                && let Some(corners) = painted_corners(
                                    &frame.context.scrolled_root(&frame.layout.tree.root),
                                    id,
                                )
                            {
                                let mut line = PathBuilder::stroke(px(1.));
                                let corners = corners.map(|(x, y)| {
                                    rect.origin
                                        + point(px(x as f32), px(y as f32)) * self.camera.zoom
                                });
                                line.add_polygon(&corners, true);
                                if let Ok(path) = line.build() {
                                    window.paint_path(path, rgb(colors.accent));
                                }
                            }
                        });
                    }
                    Err(err) => {
                        unrenderable += 1;
                        window.paint_quad(fill(rect, rgb(colors.muted)));
                        let marker = if err.contains("unverified · not-rendered") {
                            "unverified · not-rendered"
                        } else {
                            "Unrenderable"
                        };
                        window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                            placeholder_label(marker, rect, colors.text, window, cx);
                        });
                    }
                }

                // Diff status indicator badge at the top-right corner of the card.
                if let Some(diff) = &self.archive.diff
                    && let Some(kind) = diff.kind_for_route(&card.route)
                {
                    let dot = px(8.);
                    let badge = Rect {
                        origin: point(rect.right() - dot - px(4.), rect.top() + px(4.)),
                        size: size(dot, dot),
                    };
                    window.paint_quad(fill(badge, rgb(colors.diff_color(kind))));
                }

                // Open review comment indicator next to diff pip.
                let open_for_card = self
                    .archive
                    .comments
                    .for_route(&card.route)
                    .iter()
                    .any(|c| c.status == super::evidence::CommentStatus::Open);
                if open_for_card {
                    let dot = px(8.);
                    let badge = Rect {
                        origin: point(rect.right() - dot * 2. - px(8.), rect.top() + px(4.)),
                        size: size(dot, dot),
                    };
                    window.paint_quad(fill(badge, rgb(colors.info)));
                }

                let text = if let Err(err) = &card.frame {
                    if err.contains("unverified · not-rendered") {
                        "unverified · not-rendered"
                    } else {
                        "Unrenderable"
                    }
                } else {
                    &card.route
                };
                let short = text
                    .rsplit('/')
                    .next()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(text);
                let max = (f32::from(rect.size.width) / 7.) as usize;
                let label = if text.chars().count() <= max {
                    text
                } else {
                    short
                };
                if max >= 3 && self.camera.label_band >= 23. && rect.size.width >= px(38.) {
                    let compact = if label.chars().count() > max {
                        format!("{}…", label.chars().take(max - 1).collect::<String>())
                    } else {
                        label.into()
                    };
                    window.with_content_mask(Some(ContentMask { bounds: shell }), |window| {
                        caption(&compact, rect, colors.text, window, cx)
                    });
                }
            }
        });
        let probe = self
            .archive
            .cards
            .iter()
            .find_map(|card| card.frame.as_ref().ok())
            .map(|f| &f.layout);
        let projects: Vec<_> = self
            .projects
            .iter()
            .enumerate()
            .map(|(idx, p)| {
                json!({
                    "key": p.entry.key,
                    "name": p.entry.name,
                    "active": idx == self.active_project
                })
            })
            .collect();
        let selected_card = self.selected.map(|i| &self.archive.cards[i]);
        let diff_summary = self.archive.diff.as_ref().map(|d| {
            json!({
                "totalChanged": d.summary.total_changed,
                "changed": d.summary.changed,
                "unchanged": d.summary.unchanged,
                "added": d.summary.added,
                "removed": d.summary.removed,
                "screensAffected": d.summary.screens_affected
            })
        });
        let screen_comments = selected_card
            .map(|c| self.archive.comments.for_route(&c.route).len())
            .unwrap_or(0);
        // Native comment controls resolve or reopen these threads by id.
        let screen_threads: Vec<_> = selected_card
            .map(|c| self.archive.comments.for_route(&c.route))
            .unwrap_or_default()
            .into_iter()
            .map(|c| {
                json!({
                    "id": c.id,
                    "author": c.author,
                    "body": c.body,
                    "status": c.status.label(),
                })
            })
            .collect();
        let slot_details = selected_card.map(|c| {
            c.choices
                .iter()
                .map(|choice| {
                    json!({
                        "id": choice.id,
                        "name": choice.name,
                        "kind": choice.kind.as_str(),
                        "current": choice.current,
                        "values": choice.values(),
                    })
                })
                .collect::<Vec<_>>()
        });
        let list_details = selected_card.map(|c| {
            c.lists
                .iter()
                .map(|list| {
                    json!({
                        "id": list.id,
                        "name": list.name,
                        "count": list.count.label(),
                        "itemCount": list.item_count(c.states.get(c.active_state)),
                        "userOverride": list.user_override,
                        "schemaKnown": list.schema_known,
                    })
                })
                .collect::<Vec<_>>()
        });
        let saved_value_sets = self.selected.map(|i| {
            let card = &self.archive.cards[i];
            self.screen_value_sets(i)
                .iter()
                .map(|set| {
                    json!({
                        "id": set.id,
                        "name": set.name,
                        "active": card.matches_value_set(set),
                        "state": set.state,
                        "overlay": set.overlay,
                        "slots": set.slots,
                        "listCounts": set.list_counts,
                    })
                })
                .collect::<Vec<_>>()
        });
        let active_value_set = self.selected.and_then(|i| {
            let card = &self.archive.cards[i];
            self.screen_value_sets(i)
                .iter()
                .find(|set| card.matches_value_set(set))
                .map(|set| set.id.clone())
        });
        let mut status = json!({
            "selection": self.selection(),
            "probeMissing": probe.map(|p| p.probe_missing),
            "missingByProbe": probe.map(|p| &p.missing_by_probe),
            "ready": self.error.is_none() && self.loading_project.is_none() && self.pending_state.is_none(),
            "loading": self.loading_project.is_some() || self.pending_state.is_some(),
            "error": self.error,
            "renderer": "gpui",
            "layoutMode": "shared",
            "width": f32::from(window.viewport_size().width),
            "height": f32::from(window.viewport_size().height),
            "cards": self.archive.cards.len(),
            "painted": painted,
            "visible": self.visible.len(),
            "edges": self.archive.edges.len(),
            "unresolved": unresolved,
            "unrenderable": unrenderable,
            "theme": self.env.color_scheme,
            "viewport": [self.env.width, self.env.height],
            "zoom": self.camera.zoom,
            "pan": [f32::from(self.camera.origin.x), f32::from(self.camera.origin.y)],
            "selected": self.selected,
            "selectedBounds": self.selected.and_then(|i| rects[i]).map(|r| [f32::from(r.origin.x), f32::from(r.origin.y), f32::from(r.size.width), f32::from(r.size.height)]),
            "node": self.node,
            "filter": self.filter,
            "slots": selected_card.map(|c| c.choices.iter().map(|s| &s.current).collect::<Vec<_>>()),
            "projects": projects,
            "activeProject": self.projects[self.active_project].entry.key,
            "tab": self.tab.as_str(),
            "state": selected_card.and_then(|c| c.active_state_label()),
            "states": selected_card.map(|c| c.states.iter().map(|s| &s.id).collect::<Vec<_>>()),
            "stateBudgetTruncated": selected_card
                .and_then(|c| c.state_truncation.as_ref())
                .or(self.archive.source_inputs_truncation.as_ref())
                .is_some(),
            "omittedStateCount": selected_card
                .and_then(|c| c.state_truncation.as_ref())
                .or(self.archive.source_inputs_truncation.as_ref())
                .map_or(0, |t| t.omitted_count),
            "overlay": selected_card.and_then(|c| c.active_overlay_name()),
            "overlays": selected_card.map(|c| c.overlays.iter().map(|o| &o.name).collect::<Vec<_>>()),
            "hasDiff": self.archive.diff.is_some(),
            "diffSummary": diff_summary,
            "commentCount": self.archive.comments.len(),
            "openComments": self.archive.comments.open_count(),
            "screenComments": screen_comments,
            "screenThreads": screen_threads,
            "writableComments": self.writable_comments(),
        });
        if let Some(obj) = status.as_object_mut() {
            obj.insert("railCompact".into(), json!(self.compact(window)));
            obj.insert("railWidth".into(), json!(self.rail_width(window)));
            obj.insert("inspectorOpen".into(), json!(self.inspecting()));
            obj.insert("slotDetails".into(), json!(slot_details));
            obj.insert("lists".into(), json!(list_details));
            obj.insert("savedValueSets".into(), json!(saved_value_sets));
            obj.insert("activeValueSet".into(), json!(active_value_set));
        }
        (self.status)(status);
        crate::raster::forward(cx);
    }
}
