//! Where the selected text is highlighted (`textSelection`, `selectionHighlightHeight`,
//! `selectionHighlightWidth`).
//!
//! The selection names text nodes and UTF-8 offsets into their literal text. The drawn lines
//! of a node are matched to that text in order: collapsed white space, removed soft hyphens
//! and added hyphens are allowed; anything else leaves the node unhighlighted and reported.
//!
//! `auto` draws what Chrome 161 draws (measured with a DOM `Range`): the highlight of a line
//! runs from the top to the bottom of its line box and across the advances of the selected
//! characters, and a space that a soft wrap collapsed at the end of the line is highlighted
//! when it is selected. The other keywords are Flutter's `BoxHeightStyle` and `BoxWidthStyle`
//! (https://api.flutter.dev/flutter/dart-ui/BoxHeightStyle.html,
//! https://api.flutter.dev/flutter/dart-ui/BoxWidthStyle.html):
//!
//! - `glyphs` (`tight`): each run from its font's ascent to its descent.
//! - `tallest-glyph`: the tallest run of the line, the same for every box on it. Flutter's
//!   documentation says so of `max`, which draws the line box instead, as `auto` does.
//! - `line-from-top` (`includeLineSpacingTop`): the line box, from the top of its tallest run
//!   on the first line.
//! - `line` and `line-to-bottom` (`includeLineSpacingMiddle`, `...Bottom`): the same, moved
//!   down by half or by all of the space above the tallest run. The last line ends with its
//!   line box. Measured in the pictures of the Flutter host.
//! - `strut` (`strut`): the strut of the paragraph around each baseline, with its
//!   `lineStrut*` values.
//! - `widest-line` (`max`): on a line the selection runs past, the highlight reaches the right
//!   edge of the widest line of the paragraph.
//!
//! Right-to-left, vertical and squeezed text is reported, not highlighted.

use super::{
    document_scope::document_scope,
    element_style::compute_element_style,
    inline_align::{Leading, relative_line_height},
    line_strut::custom_strut,
    output::{BoxNode, BoxTree, LayoutInput, TextLineFragment},
    style_values::keyword,
    text_rules::TextRules,
    text_style::{font_environment, text_style},
    zoom::apply_element_zoom,
};
use crate::measure::{TextMeasurer, TextStyle};
use crate::style::{ComputedStyle, LayoutEnvironment, RootFontUnits};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The highlight of the selected part of one drawn line fragment, in the coordinates of the
/// box that holds the fragment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionBox {
    /// The index of the fragment in the box's `text_lines`.
    pub fragment: usize,
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    /// Where the selected glyphs start and end, which take the highlight's text style.
    pub glyphs: (f64, f64),
}

/// One end of a selection, in the coordinates of the box with this id.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionEnd {
    pub owner: String,
    /// The text node there.
    pub text: String,
    pub x: f64,
    pub top: f64,
    pub bottom: f64,
}

/// The highlights of a selection, by the id of the box that holds the text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextSelectionBoxes {
    pub boxes: BTreeMap<String, Vec<SelectionBox>>,
    /// Where the selection starts and ends: the first and the last highlight in document order.
    pub ends: Option<(SelectionEnd, SelectionEnd)>,
    /// Text that is selected but not highlighted, and why: `(box id, reason)`.
    pub unresolved: Vec<(String, String)>,
}

/// How one text node is highlighted.
struct Node {
    text: String,
    marked_spaces: bool,
    height: String,
    width: String,
    /// The ascent and the descent of the strut of its paragraph.
    strut: (f64, f64),
}

/// The highlights of the model's selection in `tree`.
pub fn text_selection_boxes(
    model: &sm::SourceModel,
    input: &LayoutInput,
    tree: &BoxTree,
    measurer: &mut dyn TextMeasurer,
) -> TextSelectionBoxes {
    let mut out = TextSelectionBoxes::default();
    let Some(selection) = &model.text_selection else {
        return out;
    };
    let Some(component) = model.components.iter().find(|c| c.id == input.component) else {
        return out;
    };
    let scope = document_scope(model, &component.root, input, None, measurer);
    let mut walk = Walk {
        measurer,
        root: scope.root,
        strut: (0.0, 0.0),
        out: Vec::new(),
    };
    walk.node(&component.root, &scope.inherited, scope.env);
    let nodes = std::mem::take(&mut walk.out);
    let ranges = selected_ranges(&nodes, selection);
    let mut drawn: BTreeMap<&str, Vec<(&BoxNode, usize)>> = BTreeMap::new();
    collect(&tree.root, &mut drawn);
    let mut runs = Vec::new();
    for (id, node, range) in ranges {
        let Some(fragments) = drawn.get(id) else {
            continue;
        };
        match across(node, range, fragments, walk.measurer) {
            Ok(found) => runs.extend(found),
            Err(reason) => {
                for (owner, _) in fragments {
                    out.unresolved.push((owner.id.clone(), reason.to_owned()));
                }
            }
        }
    }
    out.unresolved.dedup();
    let mut lines = Lines::default();
    for (index, run) in runs.iter().enumerate() {
        let past = runs[index + 1..]
            .iter()
            .any(|later| later.line() != run.line());
        let Some(highlight) = lines.highlight(run, past, walk.measurer) else {
            out.unresolved.push((
                run.owner.id.clone(),
                format!(
                    "selectionHighlightHeight `{}` or selectionHighlightWidth `{}` is not known",
                    run.node.height, run.node.width
                ),
            ));
            continue;
        };
        let end = |x| SelectionEnd {
            owner: run.owner.id.clone(),
            text: run.shown().node_id.clone().unwrap_or_default(),
            x,
            top: highlight.top,
            bottom: highlight.bottom,
        };
        out.ends = Some(match out.ends.take() {
            Some((start, _)) => (start, end(highlight.right)),
            None => (end(highlight.left), end(highlight.right)),
        });
        out.boxes
            .entry(run.owner.id.clone())
            .or_default()
            .push(highlight);
    }
    out
}

/// The text nodes in document order with how each is highlighted. The styles are computed
/// as [`super::units`] computes them.
struct Walk<'a, 'm> {
    measurer: &'m mut dyn TextMeasurer,
    root: Option<(Option<f64>, RootFontUnits)>,
    /// The strut of the block around the current node.
    strut: (f64, f64),
    out: Vec<(&'a str, Node)>,
}

impl<'a> Walk<'a, '_> {
    fn node(&mut self, node: &'a sm::Node, inherited: &ComputedStyle, env: LayoutEnvironment) {
        let sm::Node::Element(element) = node else {
            for child in node.children() {
                self.node(child, inherited, env);
            }
            return;
        };
        let mut style = compute_element_style(element, inherited, env);
        let env = apply_element_zoom(&mut style, env);
        let (env, line_height) = font_environment(
            &mut style,
            inherited,
            env,
            self.measurer,
            self.root.unwrap_or_default(),
            self.root.is_none(),
        );
        if self.root.is_none() {
            self.root = Some((line_height, env.font.root));
        }
        let word = |property| {
            keyword(&style.values, property)
                .unwrap_or("auto")
                .to_owned()
        };
        let outer = self.strut;
        if keyword(&style.values, sm::StyleProperty::Display) != Some("inline") {
            self.strut = self.strut_of(&style, env);
        }
        for child in &element.children {
            let sm::Node::Text(text) = child else {
                self.node(child, &style, env);
                continue;
            };
            self.out.push((
                text.id.as_str(),
                Node {
                    text: sm::literal_text(&text.parts).unwrap_or_default(),
                    marked_spaces: crate::invisible_marks::Marks::of(keyword(
                        &style.values,
                        sm::StyleProperty::InvisibleCharacterMarks,
                    ))
                    .spaces,
                    height: word(sm::StyleProperty::SelectionHighlightHeight),
                    width: word(sm::StyleProperty::SelectionHighlightWidth),
                    strut: self.strut,
                },
            ));
        }
        self.strut = outer;
    }

    fn strut_of(&mut self, style: &ComputedStyle, env: LayoutEnvironment) -> (f64, f64) {
        let text = text_style(style, env);
        let share = TextRules::of(style, env).leading_share;
        match custom_strut(style, &text, env, share, self.measurer) {
            Some(Ok(strut)) => (strut.ascent, strut.descent),
            Some(Err(_)) | None => {
                Leading::of(&text, relative_line_height(style), share, self.measurer).strut(1.0)
            }
        }
    }
}

/// The selected byte range of each node the selection covers.
fn selected_ranges<'a>(
    nodes: &'a [(&'a str, Node)],
    selection: &sm::TextSelection,
) -> Vec<(&'a str, &'a Node, (usize, usize))> {
    let at = |id: &str| nodes.iter().position(|(node, _)| *node == id);
    let (Some(first), Some(last)) = (at(&selection.start.node), at(&selection.end.node)) else {
        return Vec::new();
    };
    (first..=last)
        .filter_map(|index| {
            let (id, node) = nodes.get(index)?;
            let start = if index == first {
                selection.start.offset
            } else {
                0
            };
            let end = if index == last {
                selection.end.offset
            } else {
                node.text.len()
            };
            (start < end).then_some((*id, node, (start, end)))
        })
        .collect()
}

/// The drawn fragments of every text node, in tree order.
fn collect<'a>(node: &'a BoxNode, out: &mut BTreeMap<&'a str, Vec<(&'a BoxNode, usize)>>) {
    for (index, fragment) in node.text_lines.iter().enumerate() {
        if let Some(id) = &fragment.node_id
            && !fragment.list_marker
        {
            out.entry(id.as_str()).or_default().push((node, index));
        }
    }
    for child in &node.children {
        collect(child, out);
    }
}

/// The source byte of each drawn character of the fragments, in order, and the end of the
/// source text each fragment covers, including the white space collapsed after it. `None`
/// when the drawn text does not follow the source text.
fn align(
    source: &str,
    fragments: &[&str],
    marked_spaces: bool,
) -> Option<Vec<(Vec<Option<usize>>, usize)>> {
    let mut chars = source.char_indices().peekable();
    let mut out = Vec::new();
    for (index, shown) in fragments.iter().enumerate() {
        let mut bytes = Vec::new();
        for ch in shown.chars() {
            loop {
                let Some(&(at, source_ch)) = chars.peek() else {
                    // A hyphen or an ellipsis drawn after the text.
                    bytes.push(None);
                    break;
                };
                if source_ch == ch
                    || (ch == ' ' && source_ch.is_whitespace())
                    || (ch == '␣'
                        && marked_spaces
                        && super::inline::white_space::wrapping_space(source_ch))
                {
                    bytes.push(Some(at));
                    chars.next();
                    break;
                }
                if source_ch.is_whitespace() || source_ch == '\u{ad}' {
                    chars.next();
                    continue;
                }
                if matches!(ch, '-' | '\u{2010}') {
                    bytes.push(None);
                    break;
                }
                return None;
            }
        }
        // White space a wrap collapsed belongs to the line before it.
        // A preserved tab, separator or marked space can start its own fragment.
        let next = fragments
            .get(index + 1)
            .and_then(|text| text.chars().next());
        while let Some(&(_, source_ch)) = chars.peek() {
            if !source_ch.is_whitespace()
                || next == Some(source_ch)
                || (marked_spaces && source_ch == ' ' && next == Some('␣'))
            {
                break;
            }
            chars.next();
        }
        let end = chars.peek().map_or(source.len(), |&(at, _)| at);
        out.push((bytes, end));
    }
    Some(out)
}

/// The selected part of one drawn fragment, before its height is known.
struct Run<'a> {
    node: &'a Node,
    owner: &'a BoxNode,
    fragment: usize,
    left: f64,
    right: f64,
    glyphs: (f64, f64),
    /// The line ends with a line break, for which only a browser draws a highlight.
    broken: bool,
}

impl<'a> Run<'a> {
    fn shown(&self) -> &'a TextLineFragment {
        &self.owner.text_lines[self.fragment]
    }

    fn line(&self) -> (&'a str, usize) {
        (self.owner.id.as_str(), self.shown().line)
    }
}

/// Why a fragment's selection cannot be placed.
fn unplaced(fragment: &TextLineFragment) -> Option<&'static str> {
    if fragment.right_to_left {
        Some("a selection in right-to-left text is not placed")
    } else if fragment.turn.is_some() {
        Some("a selection in vertical text is not placed")
    } else if fragment.squeeze.is_some() {
        Some("a selection in squeezed or stretched text is not placed")
    } else {
        None
    }
}

/// The selected part of each drawn fragment of a node.
fn across<'a>(
    node: &'a Node,
    (start, end): (usize, usize),
    fragments: &[(&'a BoxNode, usize)],
    measurer: &mut dyn TextMeasurer,
) -> Result<Vec<Run<'a>>, &'static str> {
    let shown: Vec<_> = fragments
        .iter()
        .map(|(owner, at)| &owner.text_lines[*at])
        .collect();
    if let Some(reason) = shown.iter().find_map(|fragment| unplaced(fragment)) {
        return Err(reason);
    }
    let texts: Vec<_> = shown
        .iter()
        .map(|fragment| fragment.text.as_str())
        .collect();
    let aligned = align(&node.text, &texts, node.marked_spaces)
        .ok_or("the drawn text does not follow the source text, so the selection is not placed")?;
    let mut runs = Vec::new();
    for (index, ((bytes, line_end), &(owner, at))) in aligned.iter().zip(fragments).enumerate() {
        let fragment = &owner.text_lines[at];
        let selected = |byte: &Option<usize>| byte.is_some_and(|byte| start <= byte && byte < end);
        let drawn_end = bytes
            .iter()
            .rev()
            .find_map(|byte| *byte)
            .and_then(|byte| Some(byte + node.text[byte..].chars().next()?.len_utf8()));
        // A space a soft wrap collapsed hangs at the end of the line, and is highlighted.
        let wraps = fragments.get(index + 1).is_some_and(|(next, at)| {
            (next.id.as_str(), next.text_lines[*at].line) != (owner.id.as_str(), fragment.line)
        });
        let hangs = wraps
            && drawn_end.is_some_and(|drawn| drawn < *line_end && start < *line_end && drawn < end);
        let first = bytes.iter().position(selected);
        let last = bytes.iter().rposition(selected).map(|last| {
            // A hyphen drawn at the end belongs to a selection that goes on.
            let added = bytes[last + 1..]
                .iter()
                .take_while(|byte| byte.is_none())
                .count();
            if end >= *line_end { last + added } else { last }
        });
        // A tab ends its fragment at the resolved stop. Graphic marks have one
        // source character and an advance independent of the font's invisible glyph.
        let placed = fragment.text.ends_with('\t')
            || fragment
                .style
                .font
                .glyphs
                .is_some_and(|shape| shape.mark.is_some());
        if !placed
            && (measurer
                .measure(&fragment.text, &fragment.style, None)
                .width
                - fragment.width)
                .abs()
                > 0.5
        {
            return Err("the line is justified or spaced, so the selection is not placed");
        }
        let at_char = |count: usize, measurer: &mut dyn TextMeasurer| {
            if placed && count == bytes.len() {
                return fragment.x + fragment.width;
            }
            let prefix: String = fragment.text.chars().take(count).collect();
            fragment.x + measurer.measure(&prefix, &fragment.style, None).width
        };
        let glyphs = match (first, last) {
            (Some(first), Some(last)) => (at_char(first, measurer), at_char(last + 1, measurer)),
            (None, None) | (Some(_), None) | (None, Some(_)) if hangs => {
                let edge = fragment.x + fragment.width;
                (edge, edge)
            }
            (None, None) | (Some(_), None) | (None, Some(_)) => continue,
        };
        let space = if hangs {
            measurer.measure(" ", &fragment.style, None).width
        } else {
            0.0
        };
        runs.push(Run {
            node,
            owner,
            fragment: at,
            left: glyphs.0,
            right: glyphs.1 + space,
            glyphs,
            broken: drawn_end.is_some_and(|drawn| node.text[drawn..].starts_with('\n')),
        });
    }
    Ok(runs)
}

/// How far one line reaches.
#[derive(Clone, Copy)]
struct Reach {
    /// The top and the bottom of its glyphs.
    glyphs: (f64, f64),
    /// The top and the bottom of its line box.
    line: (f64, f64),
}

impl Reach {
    /// The line box moved down by `part` of the space above its glyphs. A paragraph starts
    /// with the glyphs of its first line and ends with its last line box.
    fn moved(self, part: f64, first: bool, last: bool) -> (f64, f64) {
        let by = (self.glyphs.0 - self.line.0) * part;
        (
            if first {
                self.glyphs.0
            } else {
                self.line.0 + by
            },
            if last { self.line.1 } else { self.line.1 + by },
        )
    }
}

/// The lines of one box and the right edge of the widest one.
type BoxLines = (BTreeMap<usize, Reach>, f64);

/// The glyph extents of the lines of each box, as Flutter's line metrics give them.
#[derive(Default)]
struct Lines {
    boxes: BTreeMap<String, BoxLines>,
}

impl Lines {
    fn of(&mut self, owner: &BoxNode, measurer: &mut dyn TextMeasurer) -> &BoxLines {
        self.boxes.entry(owner.id.clone()).or_insert_with(|| {
            let mut lines = BTreeMap::<usize, Reach>::new();
            let mut widest = f64::NEG_INFINITY;
            for fragment in &owner.text_lines {
                let own = Reach {
                    glyphs: glyph_extent(fragment, measurer),
                    line: (fragment.y, fragment.y + fragment.height),
                };
                let both = |a: (f64, f64), b: (f64, f64)| (a.0.min(b.0), a.1.max(b.1));
                let line = lines.entry(fragment.line).or_insert(own);
                *line = Reach {
                    glyphs: both(line.glyphs, own.glyphs),
                    line: both(line.line, own.line),
                };
                widest = widest.max(fragment.x + fragment.width);
            }
            (lines, widest)
        })
    }

    /// The highlight of a run. `past` tells whether the selection goes on past its line.
    fn highlight(
        &mut self,
        run: &Run<'_>,
        past: bool,
        measurer: &mut dyn TextMeasurer,
    ) -> Option<SelectionBox> {
        let fragment = run.shown();
        let (lines, widest) = self.of(run.owner, measurer).clone();
        let line = *lines.get(&fragment.line)?;
        let first = lines.keys().next() == Some(&fragment.line);
        let last = lines.keys().next_back() == Some(&fragment.line);
        let (top, bottom) = match run.node.height.as_str() {
            "auto" => (fragment.y, fragment.y + fragment.height),
            "glyphs" => glyph_extent(fragment, measurer),
            "tallest-glyph" => line.glyphs,
            "line-from-top" => line.moved(0.0, first, last),
            "line" => line.moved(0.5, first, last),
            "line-to-bottom" => line.moved(1.0, first, last),
            "strut" => {
                let (ascent, descent) = run.node.strut;
                (
                    fragment.metric_baseline() - ascent,
                    fragment.metric_baseline() + descent,
                )
            }
            _ => return None,
        };
        let last_on_line = fragment.x + fragment.width
            >= run
                .owner
                .text_lines
                .iter()
                .filter(|other| other.line == fragment.line)
                .map(|other| other.x + other.width)
                .fold(f64::NEG_INFINITY, f64::max);
        let own = if run.broken { run.glyphs.1 } else { run.right };
        let right = match run.node.width.as_str() {
            "auto" => run.right,
            "glyphs" => own,
            "widest-line" if past && last_on_line => own.max(widest),
            "widest-line" => own,
            _ => return None,
        };
        Some(SelectionBox {
            fragment: run.fragment,
            left: run.left,
            top,
            right,
            bottom,
            glyphs: run.glyphs,
        })
    }
}

/// How far the glyphs of a fragment reach above and below its baseline: the ascent and
/// descent of its first available font.
fn glyph_extent(fragment: &TextLineFragment, measurer: &mut dyn TextMeasurer) -> (f64, f64) {
    let natural = TextStyle {
        line_height: None,
        ..fragment.style.clone()
    };
    let (ascent, descent) = measurer
        .first_available_font_metrics(&natural)
        .unwrap_or_else(|| {
            let probe = measurer.measure(" ", &natural, None);
            (probe.ascent, (probe.height - probe.ascent).max(0.0))
        });
    (
        fragment.metric_baseline() - ascent,
        fragment.metric_baseline() + descent,
    )
}
