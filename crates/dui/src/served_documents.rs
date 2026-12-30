//! Tells a changed document from one that only names its scripts and stylesheets by other
//! addresses, as a server does to make a browser load a changed file again.

use dui_core::html_parser::{HtmlAttribute, HtmlNode, HtmlNodeKind, parse};
use std::ops::Range;

/// The address of a script or stylesheet as an element of the document writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Link {
    pub(crate) written: String,
    /// What the element loads it as (Fetch, "destination").
    pub(crate) destination: &'static str,
}

/// The links of the document `before` with those that `after` has in their places; nothing when
/// anything else differs as well.
pub(crate) fn readdressed(before: &str, after: &str) -> Option<Vec<(Link, Link)>> {
    let (old, new) = (tags(before)?, tags(after)?);
    if old.len() != new.len() || others(before, &old).ne(others(after, &new)) {
        return None;
    }
    let mut pairs = Vec::new();
    for (old, new) in old.into_iter().zip(new) {
        if old.name != new.name || old.others != new.others {
            return None;
        }
        if old.link != new.link {
            pairs.push((old.link, new.link));
        }
    }
    Some(pairs)
}

/// The links of the document `text` and where their addresses stand, but for one that is written
/// with character references.
pub(crate) fn addresses(text: &str) -> Option<Vec<(Range<usize>, Link)>> {
    let place = |tag: Tag| {
        let (start, end) = tag.range;
        let at = start + text.get(start..end)?.find(&tag.link.written)?;
        Some((at..at + tag.link.written.len(), tag.link))
    };
    Some(tags(text)?.into_iter().filter_map(place).collect())
}

/// The start tag of an element that loads a script or a stylesheet.
struct Tag {
    range: (usize, usize),
    name: String,
    link: Link,
    /// Its attributes but the address.
    others: Vec<HtmlAttribute>,
}

/// These tags in the order of the text. Nothing for a document with a base address of its own,
/// which its links would have to be read against.
fn tags(text: &str) -> Option<Vec<Tag>> {
    let document = parse(text);
    if document.nodes.iter().any(|node| node.tag() == Some("base")) {
        return None;
    }
    let mut tags: Vec<_> = document.nodes.iter().filter_map(tag).collect();
    tags.sort_by_key(|tag| tag.range);
    Some(tags)
}

fn tag(node: &HtmlNode) -> Option<Tag> {
    let HtmlNodeKind::Element {
        tag,
        attrs,
        start_tag_start,
        start_tag_end,
        ..
    } = &node.kind
    else {
        return None;
    };
    let (address, destination) = match tag.as_str() {
        "script" => ("src", "script"),
        "link" => ("href", linked_as(node.attr("rel")??)?),
        _ => return None,
    };
    let written = node.attr(address)??.to_owned();
    let others = attrs.iter().filter(|it| it.qualified_name() != address);
    Some(Tag {
        range: (*start_tag_start, *start_tag_end),
        name: tag.clone(),
        link: Link {
            written,
            destination,
        },
        others: others.cloned().collect(),
    })
}

/// What a `link` element with this `rel` loads, when that is a script or a stylesheet.
fn linked_as(rel: &str) -> Option<&'static str> {
    let has = |wanted: &str| {
        let mut kinds = rel.split_ascii_whitespace();
        kinds.any(|kind| kind.eq_ignore_ascii_case(wanted))
    };
    if has("stylesheet") {
        Some("style")
    } else {
        has("modulepreload").then_some("script")
    }
}

/// The text around the `tags`.
fn others<'a>(text: &'a str, tags: &[Tag]) -> impl Iterator<Item = &'a str> {
    let ends = tags.iter().map(|tag| tag.range.0).chain([text.len()]);
    let starts = [0].into_iter().chain(tags.iter().map(|tag| tag.range.1));
    let parts: Vec<_> = starts.zip(ends).collect();
    parts.into_iter().map(|(from, to)| &text[from..to])
}
