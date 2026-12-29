use super::super::idl::{Place, aliases, implicit_names};
use super::{
    Catalog, Path, Report, Result, Set, Target, UNFORGEABLE_CONFLICT, Value, attribute, json, text,
};

impl Path<'_> {
    pub(super) fn separate_factories(self) -> bool {
        let spec = &self.decl.row.details;
        self.member.is_none()
            && !self.decl.partial()
            && spec["kind"] == "interface"
            && attribute(spec, "LegacyFactoryFunction").is_some()
            && (attribute(spec, "LegacyNamespace").is_some()
                || attribute(spec, "LegacyNoInterfaceObject").is_some())
    }

    fn factories(self) -> Result<Set<String>> {
        self.host.row.details["extAttrs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|a| a["name"] == "LegacyFactoryFunction")
            .map(|a| text(&a["rhs"], "value").map(str::to_owned))
            .collect()
    }

    fn bindings(
        self,
        catalog: &Catalog<'_>,
        global: Option<&str>,
    ) -> Result<(Vec<Target>, Option<&'static str>)> {
        let host = self.host.row;
        let spec = &host.details;
        let callback = spec["kind"] == "callback interface";
        if self.factories_only {
            let targets = self
                .factories()?
                .into_iter()
                .map(|name| Target {
                    receiver: String::new(),
                    place: Place::Global,
                    name,
                })
                .collect();
            return Ok((targets, None));
        }
        if self.member.is_none() && (self.decl.mixin() || self.decl.partial()) {
            return Ok((vec![], Some("structural-declaration")));
        }
        if let Some(reason) = catalog.receiver_gap(self.host, global) {
            return Ok((vec![], Some(reason)));
        }
        if callback && self.member.is_none() && !catalog.constants.contains(host.name.as_str()) {
            return Ok((vec![], Some("callback-without-constants")));
        }
        let nested = attribute(spec, "LegacyNamespace")
            .map(|a| text(&a["rhs"], "value"))
            .transpose()?;
        let mut targets = Vec::new();
        let mut add = |receiver: &str, place, name: &str| {
            targets.push(Target {
                receiver: receiver.to_owned(),
                place,
                name: name.to_owned(),
            })
        };
        if self.member.is_none_or(|m| m["type"] == "constructor") {
            if let Some(namespace) = nested {
                add(namespace, Place::Static, &host.name);
            } else {
                add("", Place::Global, &host.name);
            }
            if self.member.is_none() && nested.is_none() {
                // With no separate receiver gate the global names share
                // one source row. Window aliases require an interface object.
                let mut names = self.factories()?;
                if global == Some("Window") {
                    names.extend(aliases(spec)?);
                }
                for alias in names {
                    add("", Place::Global, &alias);
                }
            }
            return Ok((targets, None));
        }
        let m = self.member.ok_or("missing IDL member")?;
        let kind = text(m, "type")?;
        if callback && kind != "const" {
            return Ok((vec![], Some("callback-operation")));
        }
        let mut names: Set<_> = implicit_names(m)?.into_iter().collect();
        if let Some(name) = m["name"].as_str().filter(|s| !s.is_empty())
            && matches!(kind, "attribute" | "operation" | "const")
        {
            names.insert(name);
        }
        if names.is_empty() {
            return Ok((
                vec![],
                Some(if kind == "operation" {
                    "anonymous-operation"
                } else {
                    "unknown-member"
                }),
            ));
        }
        let place = if callback || spec["kind"] == "namespace" || m["special"] == "static" {
            Place::Static
        } else if attribute(spec, "Global").is_some() {
            Place::Global
        } else if attribute(m, "LegacyUnforgeable").is_some() {
            Place::Instance
        } else {
            Place::Prototype
        };
        let receiver = nested.map_or_else(|| host.name.clone(), |ns| format!("{ns}.{}", host.name));
        for name in names {
            if place != Place::Global || global == Some(host.name.as_str()) {
                add(&receiver, place, name);
            }
            if kind == "const" && place != Place::Static {
                add(&receiver, Place::Static, name);
                // Web IDL §3.7.3 defines constants on the prototype even
                // when regular members are installed on the global itself.
                if place == Place::Global {
                    add(&receiver, Place::Prototype, name);
                }
            }
        }
        Ok((targets, None))
    }
}

impl<'a> Report<'a> {
    pub(super) fn add(&mut self, catalog: &Catalog<'a>, path: Path<'a>) -> Result {
        if path.edge.is_some() && !path.host.mixin() {
            self.overloads.add(path);
        }
        if path.original.is_none() || path.host.mixin() {
            self.unresolved(catalog, path);
            return Ok(());
        }
        let scope = path.globals(catalog);
        let empty = Set::new();
        let exposed = scope.as_ref().unwrap_or(&empty);
        let mut contexts = catalog.contexts(exposed);
        // A global name can denote several interfaces, but only the
        // implementing global object gets the regular members (§3.3.8).
        // Constants also have static and prototype targets in every realm
        // exposing the interface, handled separately in bindings().
        let global_only = attribute(&path.host.row.details, "Global").is_some()
            && path.member.is_some_and(|m| {
                m["type"] != "const" && m["type"] != "constructor" && m["special"] != "static"
            });
        if global_only && contexts.contains(path.host.row.name.as_str()) {
            contexts.retain(|&global| global == path.host.row.name);
        }
        let member = path.member.is_some();
        let linked = catalog.linked.contains(path.id);
        let mut base = path.provenance(catalog);
        base["host"] = json!(path.host.id);
        base["exposed"] = json!(scope);
        let conflict = path
            .regular_name()
            .and_then(|name| self.locations.shadowed.get(&(path.host.id, name)));
        if let Some(sources) = conflict {
            base["conflictingSources"] = json!(sources);
        }
        let shadowed = conflict.is_some();
        let window = contexts.contains("Window");
        if contexts.is_empty() {
            let (_, reason) = path.bindings(catalog, None)?;
            base["global"] = Value::Null;
            let fallback = if scope.is_none() {
                "missing-exposure"
            } else if exposed.is_empty() {
                "empty-exposure"
            } else {
                "unknown-global"
            };
            base["reason"] = json!(reason.unwrap_or(fallback));
            if member && !linked {
                self.unlinked
                    .entry(reason.unwrap_or(fallback))
                    .or_default()
                    .insert(path.id);
            }
            self.rows.push(base);
            return Ok(());
        }
        for global in contexts {
            let on_window = global == "Window";
            let (mut targets, reason) = if global_only && global != path.host.row.name
                || member && !catalog.visible(path.host.id, global)
            {
                // A wider member annotation cannot supply a receiver in a
                // global where the containing interface is unavailable.
                (vec![], Some("receiver-not-exposed"))
            } else {
                path.bindings(catalog, Some(global))?
            };
            let reason = reason.or(shadowed.then_some(UNFORGEABLE_CONFLICT));
            if !window && reason.is_none() {
                if member && path.edge.is_some() && linked {
                    self.other_hosts.insert((path.id, path.host.id));
                }
                if !member {
                    self.outside.insert(path.id);
                }
            }
            if member && !linked {
                let why = reason.unwrap_or(if window {
                    "missing-window-probe"
                } else {
                    "outside-window"
                });
                self.unlinked.entry(why).or_default().insert(path.id);
            }
            let mut row = base.clone();
            row["global"] = json!(global);
            if let Some(note) = reason {
                row["reason"] = json!(note);
            }
            if on_window {
                let mut indices = Set::new();
                for t in &targets {
                    if let Some(&(index, sources)) = catalog.window.get(t)
                        && sources.contains(path.id)
                    {
                        indices.insert(index);
                        self.matched.insert((index, path.id));
                    } else {
                        self.missing.push(json!([path.id, t]));
                    }
                }
                row["windowProbes"] = json!(indices);
            }
            // The old Window ordinal is still source evidence. A forbidden
            // redeclaration cannot provide another concrete check.
            if shadowed {
                targets.clear();
            }
            row["targets"] = json!(targets);
            self.locations
                .add(global, targets, path, self.rows.len(), reason);
            self.rows.push(row);
        }
        Ok(())
    }
}
