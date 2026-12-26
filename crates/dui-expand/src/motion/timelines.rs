//! Resolve named progress timelines on the expanded tree (Scroll-driven Animations 1 §4).
//! A timeline is a model source or subject. Playback supplies its actual progress.

use super::declared::Lists;
use super::nodes::{Nodes, Styled};
use dui_core::source_model::animation::{AnimationTimeline, ScrollAxis, TimelineRange};
use dui_css::progress_timeline::{self as css, Scope};
use std::collections::BTreeMap;

const UNKNOWN: &str = "the named timeline's declaration or scope cannot be determined";
const MISSING: &str = "no matching named timeline is proven on this element or in its scope";
const MULTIPLE: &str = "several elements define the named timeline in this scope";
const INSET: &str = "the view timeline inset needs geometry outside the model timeline";

#[derive(Clone, Copy)]
enum Driver {
    Scroll(ScrollAxis),
    View(ScrollAxis),
    NeedsInset,
}

impl Driver {
    fn bind(
        self,
        id: &str,
        range: Option<TimelineRange>,
    ) -> Result<AnimationTimeline, &'static str> {
        match self {
            Self::Scroll(axis) => Ok(AnimationTimeline::Scroll {
                axis,
                source: Some(id.to_owned()),
                range,
            }),
            Self::View(axis) => Ok(AnimationTimeline::View {
                axis,
                subject: Some(id.to_owned()),
                range,
            }),
            Self::NeedsInset => Err(INSET),
        }
    }
}

struct Local {
    scope: Scope,
    drivers: BTreeMap<String, Driver>,
}

impl Local {
    fn read(node: &Styled) -> Option<Self> {
        if node.uncertain_timeline {
            return None;
        }
        let scopes = Lists::read(node, css::SCOPE, &[css::SCOPE]);
        let values = scopes.values()?;
        let scope = css::scope(values.get(css::SCOPE).copied().unwrap_or("none"))?;
        let mut drivers = BTreeMap::new();
        // Later entries win within each list. Scroll wins a same-element name clash.
        for (shorthand, longhands, view) in [
            ("view-timeline", css::VIEW.as_slice(), true),
            ("scroll-timeline", css::SCROLL.as_slice(), false),
        ] {
            let lists = Lists::read(node, shorthand, longhands);
            if lists.is_empty() {
                continue;
            }
            for def in css::definitions(&lists.values()?, view)? {
                let driver = if !view {
                    Driver::Scroll(def.axis)
                } else if def.automatic_inset {
                    Driver::View(def.axis)
                } else {
                    Driver::NeedsInset
                };
                drivers.insert(def.name, driver);
            }
        }
        Some(Self { scope, drivers })
    }
}

/// Built only for screens with a named animation reference.
pub(super) struct Sources<'a> {
    nodes: &'a Nodes,
    declarations: BTreeMap<&'a str, Option<Local>>,
}

impl<'a> Sources<'a> {
    pub fn new(nodes: &'a Nodes) -> Self {
        let declarations = nodes
            .0
            .iter()
            .filter(|(_, node)| {
                node.uncertain_timeline
                    || node
                        .unmodeled
                        .iter()
                        .any(|style| super::declared::timeline_property(&style.css_property))
            })
            .map(|(id, node)| (id.as_str(), Local::read(node)))
            .collect();
        Self {
            nodes,
            declarations,
        }
    }

    pub fn resolve(
        &self,
        target: &str,
        name: &str,
        range: Option<TimelineRange>,
    ) -> Result<AnimationTimeline, &'static str> {
        for id in self.nodes.chain(target) {
            let Some(local) = self.declarations.get(id) else {
                continue;
            };
            let local = local.as_ref().ok_or(UNKNOWN)?;
            if let Some(driver) = local.drivers.get(name) {
                return driver.bind(id, range);
            }
            if local.scope.contains(name) {
                return self.scoped(id, name, range);
            }
        }
        Err(MISSING)
    }

    // Only cross branches at an explicit scope with a unique source. Never use
    // node-id order as flat tree order, or see through an intervening scope.
    fn scoped(
        &self,
        root: &str,
        name: &str,
        range: Option<TimelineRange>,
    ) -> Result<AnimationTimeline, &'static str> {
        let mut found = None;
        for (&id, local) in &self.declarations {
            if root == id || !self.nodes.chain(id).any(|parent| parent == root) {
                continue;
            }
            let mut hidden = false;
            for inner in self.nodes.chain(id).take_while(|parent| *parent != root) {
                if let Some(declaration) = self.declarations.get(inner)
                    && declaration.as_ref().ok_or(UNKNOWN)?.scope.contains(name)
                {
                    hidden = true;
                    break;
                }
            }
            if hidden {
                continue;
            }
            if let Some(driver) = local.as_ref().ok_or(UNKNOWN)?.drivers.get(name)
                && found.replace((id, driver)).is_some()
            {
                return Err(MULTIPLE);
            }
        }
        let (id, driver) = found.ok_or(MISSING)?;
        driver.bind(id, range)
    }
}
