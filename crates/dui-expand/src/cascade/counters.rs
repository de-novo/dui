//! Counters and quotation depth for generated content.
//!
//! Elements are visited in tree order, with `::before` and `::after` boxes as the first and
//! last child of their element (CSS Lists 3 §4, CSS Generated Content 3 §3.2).
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::Tri;
use dui_core::source_model as sm;
use dui_css::content::{CounterEntry, Quotes, quotes};
mod inputs;
pub(super) use inputs::Inputs;

pub(super) struct Counter {
    name: String,
    /// Parent of the element that created it. The counter's scope is that parent's subtree.
    scope: Option<usize>,
    value: Result<i64, String>,
    // Only operations on this particular instance can be consumed by a read.
    pending: Vec<(usize, &'static str)>,
}

#[derive(Default)]
pub(super) struct Counters {
    /// Whether any content can read a counter; otherwise none is tracked.
    tracked: bool,
    live: Vec<Counter>,
    pub(super) inputs: Inputs,
    quote_depth: usize,
    /// Once a counter or quote operation is not proven, no later value is.
    unknown: Option<String>,
    unknown_quotes: Option<String>,
}

fn reads_counters(table: &sm::BuiltCssCascade) -> bool {
    // Escaped and mixed-case function tokens, and functions supplied
    // through an inline custom property, must also enable tracking.
    table
        .rules
        .iter()
        .flat_map(|rule| &rule.declarations)
        .any(|declaration| {
            let possible = |text: &str| {
                text.contains('\\')
                    || text
                        .as_bytes()
                        .windows(7)
                        .any(|part| part.eq_ignore_ascii_case(b"counter"))
                    || super::custom_properties::find_var_call(text).is_some()
            };
            declaration.css_property == "content"
                && (possible(&declaration.from.text)
                    || declaration.longhands.iter().any(|longhand| {
                        super::value_text::raw_text(&longhand.value).is_some_and(possible)
                    }))
        })
}

impl Counters {
    pub(super) fn new(table: &sm::BuiltCssCascade) -> Self {
        Self {
            tracked: reads_counters(table),
            ..Self::default()
        }
    }

    /// Apply an element's or generated box's own counter properties. `rendered` is false
    /// for an element without a box, which cannot change a counter (CSS Lists 3 §4.5).
    pub(super) fn enter(
        &mut self,
        ctx: ElementCascadeCtx<'_>,
        inline: &[sm::UnmodeledStyle],
        rendered: Tri,
    ) {
        if !self.tracked || self.unknown.is_some() {
            return;
        }
        let parent = ctx.tree.element(ctx.element).parent;
        self.live.retain(|counter| {
            counter
                .scope
                .is_none_or(|scope| within(ctx.tree, parent, scope))
        });
        for property in ["counter-reset", "counter-increment", "counter-set"] {
            let Some(list) = self.inputs.property(ctx, inline, property) else {
                continue;
            };
            // A display:contents parent has a computed value that its
            // children can inherit, even though it performs no operations.
            if rendered == Tri::No {
                continue;
            }
            let list = match list {
                Ok(list) => list,
                Err(reason) => {
                    self.unknown = Some(reason);
                    self.inputs.incomplete();
                    return;
                }
            };
            if !list.is_empty() && rendered != Tri::Yes {
                self.unknown = Some("whether a counting element has a box is not proven".into());
                self.inputs.incomplete();
                return;
            }
            for entry in list.iter() {
                self.change(ctx.element, property, parent, entry);
            }
        }
    }

    fn change(
        &mut self,
        element: usize,
        property: &'static str,
        parent: Option<usize>,
        entry: &CounterEntry,
    ) {
        let name = &entry.name;
        let index = if property == "counter-reset" {
            let start = if entry.reversed && entry.value.is_none() {
                Err(format!(
                    "the automatic start of reversed({name}) is not proven"
                ))
            } else {
                Ok(entry.value.unwrap_or(0))
            };
            self.create(name.clone(), parent, start)
        } else {
            self.live
                .iter()
                .rposition(|counter| counter.name == *name)
                .unwrap_or_else(|| self.create(name.clone(), parent, Ok(0)))
        };
        let counter = &mut self.live[index];
        counter.pending.push((element, property));
        if property == "counter-reset" {
            return;
        }
        if property == "counter-set" {
            counter.value = Ok(entry.value.unwrap_or(0));
        } else if let Ok(value) = &counter.value {
            counter.value = value
                .checked_add(entry.value.unwrap_or(1))
                .ok_or_else(|| format!("counter {name} exceeds the supported integer range"));
        }
    }

    /// A new counter replaces one that an earlier sibling, or the same element, created.
    fn create(&mut self, name: String, scope: Option<usize>, value: Result<i64, String>) -> usize {
        if let Some(at) = self
            .live
            .iter()
            .rposition(|counter| counter.name == name)
            .filter(|at| self.live[*at].scope == scope)
        {
            self.live.remove(at);
        }
        self.live.push(Counter {
            name,
            scope,
            value,
            pending: Vec::new(),
        });
        self.live.len() - 1
    }

    pub(super) fn text(
        &mut self,
        ctx: ElementCascadeCtx<'_>,
        name: &str,
        separator: Option<&str>,
        style: &str,
        visible: bool,
    ) -> Result<String, String> {
        if name == "list-item" {
            return Err("the implicit list-item counter is not modeled in content".into());
        }
        if !self.tracked {
            return Err("the counter value is not proven".into());
        }
        if let Some(reason) = &self.unknown {
            return Err(reason.clone());
        }
        let represent = |value: i64| {
            if style == "none" {
                Ok(String::new())
            } else {
                super::marker::counter_representation(style, value)
                    .ok_or_else(|| format!("counter style {style} is not modeled"))
            }
        };
        if !self.live.iter().any(|counter| counter.name == name) {
            // Reading a counter that does not exist creates it here with value 0.
            let parent = ctx.tree.element(ctx.element).parent;
            self.create(name.to_owned(), parent, Ok(0));
        }
        let mut values = self
            .live
            .iter_mut()
            .filter(|counter| counter.name == name)
            .map(|counter| {
                let text = represent(counter.value.clone()?)?;
                if visible {
                    self.inputs
                        .read(ctx.element, name, counter.pending.drain(..));
                }
                Ok::<_, String>(text)
            });
        match separator {
            Some(separator) => Ok(values.collect::<Result<Vec<_>, _>>()?.join(separator)),
            None => values
                .next_back()
                .ok_or_else(|| "missing counter".to_owned())?,
        }
    }

    pub(super) fn quote(
        &mut self,
        ctx: ElementCascadeCtx<'_>,
        open: bool,
        drawn: bool,
    ) -> Result<String, String> {
        if let Some(reason) = &self.unknown_quotes {
            return Err(reason.clone());
        }
        let depth = if open {
            self.quote_depth += 1;
            self.quote_depth - 1
        } else {
            // A close-quote without its open-quote draws nothing.
            let Some(depth) = self.quote_depth.checked_sub(1) else {
                return Ok(String::new());
            };
            self.quote_depth = depth;
            depth
        };
        if !drawn {
            return Ok(String::new());
        }
        let pairs = match used_quotes(ctx)? {
            Quotes::None => return Ok(String::new()),
            Quotes::Pairs(pairs) => pairs,
            Quotes::Auto => language_quotes(ctx.tree, ctx.element)?
                .iter()
                .map(|(open, close)| ((*open).to_owned(), (*close).to_owned()))
                .collect(),
        };
        let pair = pairs.get(depth).or(pairs.last());
        Ok(pair.map_or_else(String::new, |(opening, closing)| {
            if open { opening } else { closing }.clone()
        }))
    }

    /// Content that is not proven may have used a counter or a quote.
    pub(super) fn content_unproven(&mut self) {
        self.inputs.incomplete();
        let reason = "earlier generated content is not proven";
        self.unknown_quotes.get_or_insert_with(|| reason.to_owned());
    }
}

fn within(tree: &ElementTree, mut element: Option<usize>, ancestor: usize) -> bool {
    while let Some(at) = element {
        if at == ancestor {
            return true;
        }
        element = tree.element(at).parent;
    }
    false
}

/// `quotes` is inherited: the nearest declaration decides.
fn used_quotes(ctx: ElementCascadeCtx<'_>) -> Result<Quotes, String> {
    let mut next = Some(ctx.element);
    while let Some(element) = next {
        let at = ElementCascadeCtx { element, ..ctx };
        if let Some(text) = super::substitution::property_text(at, "quotes")? {
            match text.trim().to_ascii_lowercase().as_str() {
                "initial" => return Ok(Quotes::Auto),
                "inherit" | "unset" | "revert" | "revert-layer" => {}
                _ => return quotes(&text).ok_or_else(|| "the quotes value is not proven".into()),
            }
        }
        next = ctx.tree.element(element).parent;
    }
    Ok(Quotes::Auto)
}

type Pair = (&'static str, &'static str);

/// `quotes: auto` in Chromium 149, measured per language. HTML leaves the choice to the
/// browser, so a language that was not measured stays unknown.
fn language_quotes(tree: &ElementTree, element: usize) -> Result<[Pair; 2], String> {
    const CURLY: [Pair; 2] = [("\u{201c}", "\u{201d}"), ("\u{2018}", "\u{2019}")];
    let mut next = Some(element);
    while let Some(at) = next {
        let record = tree.element(at);
        if record.attrs_open || record.unknown_attrs.contains("lang") {
            return Err("the content language is not proven".into());
        }
        if let Some(language) = record.attrs.get("lang") {
            let primary = language.split('-').next().unwrap_or_default();
            return match primary.to_ascii_lowercase().as_str() {
                "" | "en" | "ko" | "zh" | "pt" | "es" => Ok(CURLY),
                "ja" => Ok([("\u{300c}", "\u{300d}"), ("\u{300e}", "\u{300f}")]),
                "fr" => Ok([("\u{ab}", "\u{bb}"), ("\u{ab}", "\u{bb}")]),
                "de" => Ok([("\u{201e}", "\u{201c}"), ("\u{201a}", "\u{2018}")]),
                "it" => Ok([("\u{ab}", "\u{bb}"), ("\u{201c}", "\u{201d}")]),
                "ru" => Ok([("\u{ab}", "\u{bb}"), ("\u{201e}", "\u{201c}")]),
                _ => Err(format!("the quotes of language {language} are not modeled")),
            };
        }
        next = record.parent;
    }
    Ok(CURLY)
}
