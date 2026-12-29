//! What a settled document shows, without keeping any of its text.
use crate::{
    files::{hash, normalize},
    json::{Json, sorted},
};
use regex::Regex;
use std::{collections::BTreeSet, sync::LazyLock};
use url::Url;

/// Only use the hash as a route when the runtime observed a hash router.
pub fn route_of(url: &Url, hash_mode: bool) -> Option<String> {
    if url.query().is_some_and(|query| !query.is_empty()) {
        return None;
    }
    let fragment = url.fragment().filter(|fragment| !fragment.is_empty());
    if hash_mode {
        fragment.filter(|f| f.starts_with('/')).map(String::from)
    } else if fragment.is_some() {
        None
    } else {
        Some(url.path().into())
    }
}

pub fn origin(url: &Url) -> String {
    url.origin().ascii_serialization()
}

#[derive(Default)]
pub struct Content {
    pub headings: Vec<String>,
    pub controls: BTreeSet<&'static str>,
    pub links: BTreeSet<String>,
    pub unmapped_links: u64,
    pub text_nodes: u64,
    pub signature: Option<String>,
}

const NATIVE: [&str; 7] = [
    "form", "button", "input", "select", "textarea", "canvas", "dialog",
];

struct Visit<'a> {
    base: Option<Url>,
    paths: &'a BTreeSet<String>,
    hash_mode: bool,
    site_prefix: Option<&'a str>,
    tokens: Vec<Json>,
    found: Content,
}

fn lower(value: &Json) -> Option<String> {
    value.str().map(str::to_lowercase)
}

#[expect(clippy::expect_used, reason = "the pattern is a constant")]
static HIDDEN_STYLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|;)\s*(?:display\s*:\s*none|visibility\s*:\s*(?:hidden|collapse))\s*(?:!\s*important\s*)?(?:;|$)")
        .expect("valid pattern")
});

fn hidden(tag: &str, attributes: &Json) -> bool {
    ["head", "style", "script", "template", "noscript"].contains(&tag)
        || !attributes["hidden"].is_none()
        || lower(&attributes["aria-hidden"]).as_deref() == Some("true")
        || attributes["style"]
            .str()
            .is_some_and(|style| HIDDEN_STYLE.is_match(style))
}

impl Visit<'_> {
    /// The mapped route a same-origin link leads to.
    fn link(&self, href: &str) -> Option<String> {
        let base = self.base.as_ref()?;
        let url = base.join(href).ok()?;
        let mut route = route_of(&url, self.hash_mode)?;
        if let Some(prefix) = self.site_prefix {
            route = route.strip_prefix(prefix).map(|rest| format!("/{rest}"))?;
        }
        (origin(&url) == origin(base)
            && (!self.hash_mode || url.path() == base.path())
            && self.paths.contains(&route))
        .then_some(route)
    }

    /// Keep heading boundaries and repeated labels. Inline markup can split a word across
    /// multiple text nodes without adding any whitespace.
    fn visit(&mut self, node: &Json, heading: &mut Option<String>) {
        let tag = node["tag"].str().unwrap_or_default();
        let attributes = &node["attributes"];
        if hidden(tag, attributes) {
            return;
        }
        if node["kind"].is("text")
            && let Some(text) = node["value"].str()
        {
            if let Some(heading) = heading {
                heading.push_str(text);
            }
            let text = normalize(text);
            if !text.is_empty() {
                self.tokens.push(text.into());
                self.found.text_nodes += 1;
            }
            return;
        }
        if tag == "a"
            && let Some(href) = attributes["href"].str()
            && !crate::files::trim(href).is_empty()
        {
            match self.link(href) {
                Some(route) => {
                    self.found.links.insert(route);
                }
                None => self.found.unmapped_links += 1,
            }
        }
        let native = NATIVE.into_iter().find(|name| *name == tag);
        if let Some(name) = native {
            if name != "input" || lower(&attributes["type"]).as_deref() != Some("hidden") {
                self.control(name);
            }
        } else if !tag.is_empty()
            && lower(&attributes["contenteditable"])
                .is_some_and(|value| ["", "true", "plaintext-only"].contains(&value.as_str()))
        {
            // Only an explicit HTML declaration, never a role, a class name or a
            // descendant inheriting editability. No assertion of interactivity.
            self.control("contenteditable");
        }
        if tag == "h1" {
            let at = self.found.headings.len();
            self.found.headings.push(String::new());
            let mut own = Some(String::new());
            self.children(node, &mut own);
            self.found.headings[at] = normalize(&own.unwrap_or_default());
        } else {
            self.children(node, heading);
        }
    }

    fn children(&mut self, node: &Json, heading: &mut Option<String>) {
        for child in node["children"].items() {
            self.visit(child, heading);
        }
    }

    fn control(&mut self, name: &'static str) {
        self.found.controls.insert(name);
        self.tokens.push(format!("<{name}>").into());
    }
}

pub fn content(
    tree: &Json,
    location: &str,
    paths: &BTreeSet<String>,
    hash_mode: bool,
    site_prefix: Option<&str>,
) -> Content {
    let mut visit = Visit {
        base: Url::parse(location).ok(),
        paths,
        hash_mode,
        site_prefix,
        tokens: Vec::new(),
        found: Content::default(),
    };
    visit.visit(tree, &mut None);
    let mut found = visit.found;
    if !visit.tokens.is_empty() {
        found.signature = Some(hash(Json::Arr(visit.tokens).text()));
    }
    found
}

/// Describe only a complete selected tree consistent with the worker counters. Never
/// export tag names, attributes, paths, text or app-provided identifiers.
pub fn mutation_pattern(tree: &Json, scripts: &Json) -> Option<Vec<String>> {
    let mut labels = BTreeSet::new();
    for (field, label) in [
        ("detachedGeneratedCount", "detached"),
        ("removedElementCount", "removed"),
        ("reinsertedElementCount", "reinserted"),
        ("shadowHostCount", "shadow"),
    ] {
        if scripts[field].count()? > 0 {
            labels.insert(label);
        }
    }
    let mut generated = 0;
    let mut remaining = 250_000;
    let mut pending = vec![tree];
    while let Some(node) = pending.pop() {
        if node["kind"].is("text") {
            continue;
        }
        let tag = node["tag"].str().filter(|_| node["kind"].is("element"))?;
        let children = node["children"].arr()?;
        if children.len() >= remaining {
            return None;
        }
        remaining -= children.len();
        pending.extend(children);
        let shipped = &node["shippedXpath"];
        if !shipped.is_undef() {
            shipped.str().filter(|path| path.starts_with('/'))?;
            continue;
        }
        generated += 1;
        let mechanism = &node["provenance"]["mechanism"];
        if mechanism.is("cloneNode") {
            labels.insert("clone");
        }
        if mechanism.is("innerHTML") {
            labels.insert("fragment");
        }
        labels.insert(match tag {
            "script" => "script",
            "style" => "style",
            "a" => "link",
            "button" | "input" | "textarea" | "select" => "control",
            "svg" | "canvas" | "img" => "graphics",
            "noscript" => "fallback",
            _ => "other",
        });
    }
    (scripts["connectedGeneratedCount"].count() == Some(generated) && !labels.is_empty())
        .then(|| sorted(labels.into_iter().map(String::from)))
}
