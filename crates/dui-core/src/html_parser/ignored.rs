//! Tags that the standard ignores, so that the tree is the one without them.

use super::HtmlRecovery;
use super::elements::{is_formatting_element, is_head_content_element};
use super::foreign::Namespace;
use super::tree::Parser;

impl Parser {
    /// HTML Standard §13.2.6.4.7: an end tag without an open element that it can close is
    /// ignored. Only the answers that this parser can prove are `true`.
    pub(super) fn ignores_end_tag(&self, tag: &str) -> bool {
        // These insert an element, or end a part of the document outside a template.
        let is_structure = matches!(tag, "html" | "head" | "body" | "frameset");
        if matches!(tag, "p" | "br")
            || is_structure && !self.stack.iter().any(|open| open.tag == "template")
        {
            return false;
        }
        // Outside the body other insertion modes decide. In a column group the tag closes it.
        let in_body = self.stack.iter().any(|entry| {
            entry.tag == "template" || Some(entry.index) == self.body_index && entry.tag == "body"
        });
        let is_plain = |entry: &super::tree::StackEntry| entry.namespace == Namespace::Html;
        // This parser closes everything at the end of the body, and the standard does not.
        if !in_body
            || self.body_end.is_some()
            || !self.stack.iter().all(is_plain)
            || self.stack.last().is_some_and(|top| top.tag == "colgroup")
        {
            return false;
        }
        for entry in self.stack.iter().skip(self.fragment_depth).rev() {
            let open = entry.tag.as_str();
            if closes(tag, open) {
                return false;
            }
            if open == "template" || stands_between(tag, open) {
                return true;
            }
        }
        true
    }

    /// The same section ignores the start tags of the document structure inside a template.
    pub(super) fn ignores_structure_tag(&mut self, tag: &str, at: usize) -> bool {
        if self.current_namespace() != Namespace::Html || !matches!(tag, "html" | "head" | "body") {
            return false;
        }
        let Some(template) = self.stack.iter().rev().find(|open| open.tag == "template") else {
            return false;
        };
        self.bodies_in_templates.push(template.index);
        // A column group ends at the tag, and this parser would keep it open.
        let is_proven = (self.stack.iter()).all(|open| open.namespace == Namespace::Html)
            && self.stack.last().is_some_and(|top| top.tag != "colgroup");
        self.note_recovery(
            at,
            if is_proven {
                HtmlRecovery::IgnoredTag
            } else {
                HtmlRecovery::Incomplete
            },
        );
        true
    }

    /// The same section ignores a part of a table where no table is open.
    pub(super) fn ignores_table_part(&mut self, tag: &str, at: usize) -> bool {
        if !is_table_part(tag) || self.current_namespace() != Namespace::Html {
            return false;
        }
        let mut is_inside = false;
        for (depth, open) in self.stack.iter().enumerate().rev() {
            match open.tag.as_str() {
                // Foreign content that holds HTML, such as `foreignObject`.
                _ if open.namespace != Namespace::Html => is_inside = true,
                // A cell or caption context uses body rules. Only a real
                // table inside the fragment can put its parts in scope.
                "td" | "th" | "caption" if depth < self.fragment_depth => continue,
                "table" => return false,
                name if is_table_part(name) => return false,
                "template" if !is_inside && !self.has_body_rules(open.index) => return false,
                "body" | "template" => {
                    self.note_recovery(at, HtmlRecovery::IgnoredTag);
                    return true;
                }
                _ => is_inside = true,
            }
        }
        false
    }

    /// §13.2.6.4.16: the first tag that a template has for a body gives the rest of it the rules
    /// of a body.
    fn has_body_rules(&self, template: usize) -> bool {
        let is_for_body = |&child: &usize| {
            let tag = self.nodes[child].tag();
            tag.is_some_and(|tag| !is_table_part(tag) && !is_head_content_element(tag))
        };
        self.bodies_in_templates.contains(&template)
            || self.nodes[template].children.iter().any(is_for_body)
    }
}

pub(super) fn is_table_part(tag: &str) -> bool {
    matches!(
        tag,
        "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
    )
}

fn is_heading(tag: &str) -> bool {
    matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// Any heading ends the open one.
fn closes(tag: &str, open: &str) -> bool {
    tag == open || is_heading(tag) && is_heading(open)
}

/// Whether the search for the element of the end tag `tag` stops at an open `open`.
fn stands_between(tag: &str, open: &str) -> bool {
    match tag {
        // A formatting element is moved out of what is open inside it. The parts of a table and
        // a form are looked up in other ways. Only one that is not open at all is ignored.
        "caption" | "colgroup" | "form" | "table" | "tbody" | "td" | "template" | "tfoot"
        | "th" | "thead" | "tr" => false,
        _ if is_formatting_element(tag) => false,
        "li" => limits_scope(open) || matches!(open, "ol" | "ul"),
        _ if is_looked_up_in_scope(tag) => limits_scope(open),
        _ => is_special(open),
    }
}

/// The end tags that need an element in scope.
fn is_looked_up_in_scope(tag: &str) -> bool {
    is_heading(tag)
        || matches!(
            tag,
            "address"
                | "applet"
                | "article"
                | "aside"
                | "blockquote"
                | "button"
                | "center"
                | "dd"
                | "details"
                | "dialog"
                | "dir"
                | "div"
                | "dl"
                | "dt"
                | "fieldset"
                | "figcaption"
                | "figure"
                | "footer"
                | "header"
                | "hgroup"
                | "listing"
                | "main"
                | "marquee"
                | "menu"
                | "nav"
                | "object"
                | "ol"
                | "pre"
                | "search"
                | "section"
                | "select"
                | "summary"
                | "ul"
        )
}

/// §13.2.4.2, "has a particular element in scope".
pub(super) fn limits_scope(tag: &str) -> bool {
    matches!(
        tag,
        "applet"
            | "caption"
            | "html"
            | "marquee"
            | "object"
            | "select"
            | "table"
            | "td"
            | "template"
            | "th"
    )
}

/// §13.2.4.2, the elements of the special category.
pub(super) fn is_special(tag: &str) -> bool {
    limits_scope(tag)
        || is_heading(tag)
        || matches!(
            tag,
            "address"
                | "area"
                | "article"
                | "aside"
                | "base"
                | "basefont"
                | "bgsound"
                | "blockquote"
                | "body"
                | "br"
                | "button"
                | "center"
                | "col"
                | "colgroup"
                | "dd"
                | "details"
                | "dir"
                | "div"
                | "dl"
                | "dt"
                | "embed"
                | "fieldset"
                | "figcaption"
                | "figure"
                | "footer"
                | "form"
                | "frame"
                | "frameset"
                | "head"
                | "header"
                | "hgroup"
                | "hr"
                | "iframe"
                | "img"
                | "input"
                | "keygen"
                | "li"
                | "link"
                | "listing"
                | "main"
                | "menu"
                | "meta"
                | "nav"
                | "noembed"
                | "noframes"
                | "noscript"
                | "ol"
                | "p"
                | "param"
                | "plaintext"
                | "pre"
                | "script"
                | "search"
                | "section"
                | "source"
                | "style"
                | "summary"
                | "tbody"
                | "textarea"
                | "tfoot"
                | "thead"
                | "title"
                | "tr"
                | "track"
                | "ul"
                | "wbr"
                | "xmp"
        )
}
