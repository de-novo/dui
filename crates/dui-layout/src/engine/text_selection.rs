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
//! - `tallest-glyph` (`max`): the tallest run of the line, the same for every box on it.
//! - `line` (`includeLineSpacingMiddle`): that, with half of the space to the line above and
//!   half of the space to the line below; none above the first line or below the last.
//! - `line-from-top`, `line-to-bottom` (`includeLineSpacingTop`, `...Bottom`): all of the space
//!   above, or below, the line.
//! - `strut` (`strut`): the strut of the paragraph around each baseline. The model has no
//!   `StrutStyle`; the strut of a block, its first available font with its line height
//!   (CSS 2 §10.8.1), is the paragraph-wide metric it has.
//! - `widest-line` (`max`): on a line the selection runs past, the highlight reaches the right
//!   edge of the widest line of the paragraph.
//!
//! Right-to-left, vertical and squeezed text is reported, not highlighted.

use super::{
    document_scope::document_scope,
    element_style::compute_element_style,
    inline_align::{Leading, relative_line_height},
    output::{BoxNode, BoxTree, LayoutInput, TextLineFragment},
    style_values::keyword,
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

/// The highlights of a selection, by the id of the box that holds the text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextSelectionBoxes {
    pub boxes: BTreeMap<String, Vec<SelectionBox>>,
    /// Text that is selected but not highlighted, and why: `(box id, reason)`.
    pub unresolved: Vec<(String, String)>,
}

/// How one text node is highlighted.
struct Node {
    text: String,
    height: String,
    width: String,
    /// The text style of the paragraph, for its strut.
    paragraph: TextStyle,
    relative: bool,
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
        for child in &element.children {
            let sm::Node::Text(text) = child else {
                self.node(child, &style, env);
                continue;
            };
            self.out.push((
                text.id.as_str(),
                Node {
                    text: sm::literal_text(&text.parts).unwrap_or_default(),
                    height: word(sm::StyleProperty::SelectionHighlightHeight),
                    width: word(sm::StyleProperty::SelectionHighlightWidth),
                    paragraph: text_style(&style, env),
                    relative: relative_line_height(&style),
                },
            ));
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
fn align(source: &str, fragments: &[&str]) -> Option<Vec<(Vec<Option<usize>>, usize)>> {
    let mut chars = source.char_indices().peekable();
    let mut out = Vec::new();
    for shown in fragments {
        let mut bytes = Vec::new();
        for ch in shown.chars() {
            loop {
                let Some(&(at, source_ch)) = chars.peek() else {
                    // A hyphen or an ellipsis drawn after the text.
                    bytes.push(None);
                    break;
                };
                if source_ch == ch || (ch == ' ' && source_ch.is_whitespace()) {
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
        while let Some(&(_, source_ch)) = chars.peek() {
            if !source_ch.is_whitespace() {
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
    let aligned = align(&node.text, &texts)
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
        let measured = measurer
            .measure(&fragment.text, &fragment.style, None)
            .width;
        if (measured - fragment.width).abs() > 0.5 {
            return Err("the line is justified or spaced, so the selection is not placed");
        }
        let at_char = |count: usize, measurer: &mut dyn TextMeasurer| {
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
        });
    }
    Ok(runs)
}

/// The lines of one box: the top and bottom of the glyphs of each line, and the right edge
/// of the widest line.
type BoxLines = (BTreeMap<usize, (f64, f64)>, f64);

/// The glyph extents of the lines of each box, as Flutter's line metrics give them.
#[derive(Default)]
struct Lines {
    boxes: BTreeMap<String, BoxLines>,
}

impl Lines {
    fn of(&mut self, owner: &BoxNode, measurer: &mut dyn TextMeasurer) -> &BoxLines {
        self.boxes.entry(owner.id.clone()).or_insert_with(|| {
            let mut lines = BTreeMap::<usize, (f64, f64)>::new();
            let mut widest = f64::NEG_INFINITY;
            for fragment in &owner.text_lines {
                let (top, bottom) = glyph_extent(fragment, measurer);
                let line = lines.entry(fragment.line).or_insert((top, bottom));
                *line = (line.0.min(top), line.1.max(bottom));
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
        let above = lines
            .range(..fragment.line)
            .next_back()
            .map(|(_, line)| line.1);
        let below = lines
            .range(fragment.line + 1..)
            .next()
            .map(|(_, line)| line.0);
        let gap_above = above.map_or(0.0, |bottom| (line.0 - bottom).max(0.0));
        let gap_below = below.map_or(0.0, |top| (top - line.1).max(0.0));
        let (top, bottom) = match run.node.height.as_str() {
            "auto" => (fragment.y, fragment.y + fragment.height),
            "glyphs" => glyph_extent(fragment, measurer),
            "tallest-glyph" => line,
            "line" => (line.0 - gap_above / 2.0, line.1 + gap_below / 2.0),
            "line-from-top" => (line.0 - gap_above, line.1),
            "line-to-bottom" => (line.0, line.1 + gap_below),
            "strut" => {
                let (ascent, descent) =
                    Leading::of(&run.node.paragraph, run.node.relative, None, measurer).strut(1.0);
                (fragment.baseline - ascent, fragment.baseline + descent)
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
        let right = match run.node.width.as_str() {
            "auto" | "glyphs" => run.right,
            "widest-line" if past && last_on_line => run.right.max(widest),
            "widest-line" => run.right,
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
    (fragment.baseline - ascent, fragment.baseline + descent)
}
