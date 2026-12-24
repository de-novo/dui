//! The used position and size of a box placed against its anchor, one axis at a time
//! (CSS Anchor Positioning 1 §3.1 and §5.2, measured in Chrome 161).

use super::*;

/// The content-size answers of the laid-out box: `(min-content, max-content, height at a
/// width)` for an available width.
pub(super) type Content<'c> = dyn FnMut(Option<f64>, f64) -> (f64, f64, f64) + 'c;

pub(super) fn place(
    frame: &Frame<'_>,
    state: &State,
    measured: Measured,
    content: &mut Content<'_>,
) -> Placement {
    let anchor = frame.placed.default.as_ref().and(frame.bounds(None));
    let tracks = anchor.and(state.area);
    let grid = grid_areas(frame, anchor, tracks);
    let mut placer = Placer {
        frame,
        state,
        measured,
        anchor,
        // Percentages of margins use the area's width (CSS Anchor Positioning 1 §3.1.1).
        width: grid[1].size(),
        width_used: Some(measured.size[1]),
    };
    let mut out = Placement {
        axes: [Axis::Insets, Axis::Insets],
        area: grid,
        fits: true,
    };
    // Horizontal first: an automatic height depends on the used width.
    for axis in [1, 0] {
        let track = tracks.map(|tracks| tracks[axis]);
        let placed = placer.axis(axis, track, grid[axis], content);
        out.area[axis] = placed.imcb;
        out.fits &= placed.fits;
        if let Some(used) = placed.used {
            out.axes[axis] = used;
        }
    }
    out
}

/// CSS Anchor Positioning 1 §3.1.1: the grid runs from the containing block's edges, or the
/// anchor's where it sticks out (Chrome 161), through the anchor's edges. Without an area the
/// whole containing block.
fn grid_areas(frame: &Frame<'_>, anchor: Option<Bounds>, tracks: Option<[Track; 2]>) -> [Span; 2] {
    [0, 1].map(|axis| match (tracks, anchor) {
        (Some(tracks), Some(bounds)) => {
            let limits = frame.limits(axis);
            // Only an anchor that sticks out of the whole containing block widens the grid.
            let [before, after] = frame.placed.keep[axis];
            let lines = [
                if before > 0.0 {
                    limits.start
                } else {
                    bounds[axis].start.min(0.0)
                },
                bounds[axis].start,
                bounds[axis].end,
                if after > 0.0 {
                    limits.end
                } else {
                    bounds[axis].end.max(limits.end)
                },
            ];
            let (from, to) = tracks[axis].lines();
            Span {
                start: lines[from],
                end: lines[to],
            }
        }
        _ => frame.whole(axis),
    })
}

struct Placer<'f, 't> {
    frame: &'f Frame<'t>,
    state: &'f State,
    measured: Measured,
    anchor: Option<Bounds>,
    width: f64,
    width_used: Option<f64>,
}

/// One axis as placed: its inset-modified containing block, whether the box fits in it, and
/// the used start and size when the pass decides them.
struct Placed {
    imcb: Span,
    fits: bool,
    used: Option<Axis>,
}

/// One axis being placed: its track, grid area, inset-modified containing block, and
/// insets and margins.
#[derive(Clone, Copy)]
struct Line {
    axis: usize,
    track: Option<Track>,
    grid: Span,
    imcb: Span,
    edges: Edges,
}

/// The insets and margins of one axis.
#[derive(Clone, Copy)]
struct Edges {
    start: Option<f64>,
    end: Option<f64>,
    margin_start: f64,
    margin_end: f64,
}

impl Placer<'_, '_> {
    fn axis(
        &mut self,
        axis: usize,
        track: Option<Track>,
        grid: Span,
        content: &mut Content<'_>,
    ) -> Placed {
        let (start_side, end_side) = sides(axis);
        let edges = Edges {
            start: self.frame.inset(self.state, start_side, grid),
            end: self.frame.inset(self.state, end_side, grid),
            margin_start: self.frame.margin(self.state, start_side, self.width),
            margin_end: self.frame.margin(self.state, end_side, self.width),
        };
        let imcb = Span {
            start: grid.start + edges.start.unwrap_or(0.0),
            end: match (track, edges.end) {
                (None, None) => self.frame.limits(axis).end,
                (Some(_), _) | (None, Some(_)) => grid.end - edges.end.unwrap_or(0.0),
            },
        };
        let line = Line {
            axis,
            track,
            grid,
            imcb,
            edges,
        };
        let align = self.alignment(axis, track, edges);
        let size = self.size(&line, align, content);
        if axis == 1 {
            self.width_used = Some(size);
        }
        if track.is_none() && align != Align::AnchorCenter {
            return Placed {
                imcb,
                fits: self.inset_fits(axis, imcb, edges, size),
                used: None,
            };
        }
        // With one inset, `normal` aligns toward it and the box may overflow (Chrome 161).
        let toward_inset = track.is_some()
            && self.state.align[axis] == Align::Normal
            && edges.start.is_some() != edges.end.is_some();
        let (start, fits) = self.aligned_start(&line, align, size, toward_inset);
        Placed {
            imcb,
            fits,
            used: Some(Axis::Placed {
                start: start + edges.margin_start,
                size,
                margins: [edges.margin_start, edges.margin_end],
            }),
        }
    }

    /// The used alignment: `normal` in an area aligns toward a single inset or by the area,
    /// and `anchor-center` without an anchor is `center`.
    fn alignment(&self, axis: usize, track: Option<Track>, edges: Edges) -> Align {
        let mut align = self.state.align[axis];
        if let Some(track) = track
            && align == Align::Normal
        {
            align = match (edges.start, edges.end) {
                (Some(_), None) => Align::Start,
                (None, Some(_)) => Align::End,
                (Some(_), Some(_)) | (None, None) => track.normal(),
            };
        }
        if self.anchor.is_none() && align == Align::AnchorCenter {
            align = Align::Center;
        }
        align
    }

    /// The used border-box size: the given size or the automatic one, inside min and max.
    fn size(&self, line: &Line, align: Align, content: &mut Content<'_>) -> f64 {
        let Line {
            axis,
            track,
            grid,
            imcb,
            edges,
        } = *line;
        let index = size_index(axis);
        let measured = self.measured;
        let border_box = |px: f64| {
            if measured.border_box {
                px
            } else {
                px + measured.insets[axis]
            }
        };
        let basis = grid.size();
        let limit = |values: &[Val; 2]| {
            self.frame
                .px(&values[index], Use::Length(axis), basis)
                .map(border_box)
        };
        let room = (imcb.size() - edges.margin_start - edges.margin_end).max(0.0);
        let stretched = align == Align::Stretch
            || (track.is_none()
                && edges.start.is_some()
                && edges.end.is_some()
                && align == Align::Normal);
        let size = limit(&self.state.size)
            .unwrap_or_else(|| self.automatic(axis, room, stretched, content));
        let size = match limit(&self.state.max) {
            Some(max) => size.min(max),
            None => size,
        };
        match limit(&self.state.min) {
            Some(min) => size.max(min),
            None => size,
        }
        .max(measured.insets[axis])
    }

    /// An automatic or intrinsic size in `room`: the width shrinks to fit unless stretched,
    /// the height is the content's at the used width.
    fn automatic(&self, axis: usize, room: f64, stretched: bool, content: &mut Content<'_>) -> f64 {
        let size = &self.state.size[size_index(axis)];
        if axis == 1 {
            let (smallest, largest, _) = content(None, room);
            size.intrinsic(smallest, largest, room).unwrap_or_else(|| {
                if stretched {
                    room
                } else {
                    largest.min(room.max(smallest))
                }
            })
        } else if stretched || size.intrinsic(0.0, 0.0, room) == Some(room) {
            room
        } else {
            content(self.width_used, room).2
        }
    }

    /// Whether a box the layout places by its insets stays in `imcb`.
    fn inset_fits(&self, axis: usize, imcb: Span, edges: Edges, size: f64) -> bool {
        let start = match (edges.start, edges.end) {
            (Some(start), _) => start + edges.margin_start,
            (None, Some(end)) => self.frame.size[axis] - end - edges.margin_end - size,
            (None, None) => return true,
        };
        start - edges.margin_start >= imcb.start - 0.5
            && start + size + edges.margin_end <= imcb.end + 0.5
    }

    /// The margin-box start by the alignment, and whether the box fits in `imcb`. An
    /// overflowing box is kept inside the containing block, or at its start when larger.
    fn aligned_start(
        &self,
        line: &Line,
        align: Align,
        size: f64,
        toward_inset: bool,
    ) -> (f64, bool) {
        let Line {
            axis, imcb, edges, ..
        } = *line;
        let outer = size + edges.margin_start + edges.margin_end;
        let start = match align {
            Align::Start | Align::Stretch | Align::Normal => imcb.start,
            Align::End => imcb.end - outer,
            Align::Center => imcb.start + (imcb.size() - outer) / 2.0,
            Align::AnchorCenter => {
                let center = self.anchor.map_or((imcb.start + imcb.end) / 2.0, |bounds| {
                    (bounds[axis].start + bounds[axis].end) / 2.0
                });
                center - outer / 2.0
            }
        };
        let limits = self.frame.limits(axis);
        let low = imcb.start.min(limits.start);
        let high = imcb.end.max(limits.end);
        let kept = |start: f64| {
            if outer > high - low {
                low
            } else {
                start.clamp(low, high - outer)
            }
        };
        if align == Align::AnchorCenter {
            // CSS Anchor Positioning 1 §5.2: shifted into the area; it overflows only when it
            // is larger.
            return if outer <= imcb.size() + 0.5 {
                (
                    start.clamp(imcb.start, (imcb.end - outer).max(imcb.start)),
                    true,
                )
            } else {
                (kept(start), false)
            };
        }
        let overflows = start < imcb.start - 0.5 || start + outer > imcb.end + 0.5;
        let start = if overflows && !toward_inset {
            kept(start)
        } else {
            start
        };
        (start, !overflows)
    }
}
