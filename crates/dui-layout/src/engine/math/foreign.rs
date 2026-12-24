//! Boxes in a formula that are laid out by the rules of CSS: tables, elements of HTML and
//! tokens with elements in them.

use super::{
    super::{atomic_baseline, element_style::block_form, orthogonal::lay_out},
    edges::{Styled, display_of, out_of_flow},
    metrics::{Metrics, grid},
    part::Part,
    prepare::Setter,
    stand_in::{declare, px, word},
};
use dui_core::source_model::{self as sm, StyleProperty as P};

impl Setter<'_> {
    /// `around` is the style of the box the part is in.
    pub(super) fn foreign(
        &mut self,
        element: &sm::Element,
        own: Styled<'_>,
        around: Styled<'_>,
    ) -> Part {
        let mut out = element.clone();
        let token = super::token::is_token(&element.tag);
        if token {
            self.block_children(&mut out.children, own);
        }
        self.children(&mut out, own);
        let display = display_of(element, own.style);
        let block = if token {
            "block"
        } else {
            block_form(&display).unwrap_or(&display)
        };
        declare(&mut out, P::Display, word(block));
        let available = around.env.width;
        let laid_out = lay_out(
            &mut *self.measurer,
            around.env,
            out.clone(),
            around.style,
            (available, true),
            true,
        );
        let (width, height, baseline) = match laid_out {
            Ok(layout) => {
                let root = &layout.tree.root;
                let baseline = atomic_baseline::of_box(root, &layout.facts);
                (root.width, root.height, baseline.map(|at| at - root.y))
            }
            Err(error) => {
                self.notes.reason(&element.id, &format!("display: {error}"));
                (0.0, 0.0, None)
            }
        };
        let ascent = if element.tag == "mtable" {
            // The middle of a table is on the axis (§3.5.1).
            height / 2.0 + grid(self.font(own).axis_height)
        } else {
            baseline.unwrap_or(height)
        };
        let margin = own.edges().margin;
        let zoom = own.env.zoom;
        for property in [P::MinWidth, P::MinHeight, P::MaxWidth, P::MaxHeight] {
            out.style.retain(|entry| entry.property != property);
        }
        declare(&mut out, P::BoxSizing, word("border-box"));
        declare(&mut out, P::Width, px(width, zoom));
        declare(&mut out, P::Height, px(height, zoom));
        Part {
            italic: 0.0,
            element: out,
            metrics: Metrics {
                width: margin.left + width + margin.right,
                ascent: margin.top + ascent,
                descent: height - ascent + margin.bottom,
            },
            core: (element.tag == "mo").then(|| super::token::core(element, own)),
            space: element.tag == "mtext",
            zoom,
            nudge: own.nudge(),
        }
    }

    /// The elements in a token are blocks, as all children of a box with a math display.
    fn block_children(&mut self, children: &mut [sm::Node], own: Styled<'_>) {
        for child in children {
            match child {
                sm::Node::Element(element) => {
                    let (style, _) = self.style(element, own.style, own.env);
                    if out_of_flow(&style) {
                        continue;
                    }
                    let display = display_of(element, &style);
                    let block = match display.as_str() {
                        "math" => Some("block math"),
                        other => block_form(other),
                    };
                    if let Some(block) = block {
                        declare(element, P::Display, word(block));
                    }
                }
                sm::Node::Fragment(fragment) => self.block_children(&mut fragment.children, own),
                _ => {}
            }
        }
    }
}
