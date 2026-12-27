use super::super::idl::{Place, aliases, implicit_names};
use super::{Catalog, Path, Report, Result, Set, Target, Value, attribute, json, text};

impl Path<'_> {
    fn bindings(
        self,
        catalog: &Catalog<'_>,
        global: Option<&str>,
    ) -> Result<(Vec<Target>, Option<&'static str>)> {
        let host = self.host.row;
        let spec = &host.details;
        let callback = spec["kind"] == "callback interface";
        if self.member.is_none() && (self.original.mixin() || self.decl.id != self.original.id) {
            return Ok((vec![], Some("structural-declaration")));
        }
        if attribute(spec, "LegacyNoInterfaceObject").is_some() {
            return Ok((vec![], Some("legacy-no-interface-object")));
        }
        if callback && self.member.is_none() && !catalog.constants.contains(host.name.as_str()) {
            return Ok((vec![], Some("callback-without-constants")));
        }
        let nested = attribute(spec, "LegacyNamespace")
            .map(|a| text(&a["rhs"], "value"))
            .transpose()?;
        if let (Some(name), Some(global)) = (nested, global) {
            let Some(namespace) = catalog
                .definitions
                .get(name)
                .filter(|d| d.row.details["kind"] == "namespace")
            else {
                return Ok((vec![], Some("missing-namespace")));
            };
            if !catalog.visible(namespace.id, global) {
                return Ok((vec![], Some("receiver-not-exposed")));
            }
        }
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
            if self.member.is_none() {
                // Legacy factory functions exist on every exposed global.
                // LegacyWindowAlias is confined to Window.
                let window = global.is_some_and(|g| catalog.globals[g].contains("Window"));
                let mut names = if window { aliases(spec)? } else { Set::new() };
                for attr in spec["extAttrs"].as_array().into_iter().flatten() {
                    if attr["name"] == "LegacyFactoryFunction" {
                        names.insert(text(&attr["rhs"], "value")?.to_owned());
                    }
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
            add(&receiver, place, name);
            if kind == "const" && place != Place::Static {
                add(&receiver, Place::Static, name);
            }
        }
        Ok((targets, None))
    }
}

impl<'a> Report<'a> {
    pub(super) fn add(&mut self, catalog: &Catalog<'a>, path: Path<'a>) -> Result {
        if path.edge.is_some() {
            self.overloads.add(path);
        }
        let scope = path.globals(catalog);
        let empty = Set::new();
        let exposed = scope.as_ref().unwrap_or(&empty);
        let contexts = catalog.contexts(exposed);
        let member = path.member.is_some();
        let linked = catalog.linked.contains(path.id);
        let mut base = json!({"source":path.id,"host":path.host.id,"exposed":scope,
            "conditions":path.conditions()});
        if path.decl.id != path.original.id {
            base["original"] = json!(path.original.id);
        }
        if let Some(edge) = path.edge {
            base["includes"] = json!(edge);
        }
        if member {
            base["declaration"] = json!(path.decl.id);
        }
        let window = contexts
            .iter()
            .any(|global| catalog.globals[global].contains("Window"));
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
            let on_window = catalog.globals[global].contains("Window");
            let (targets, reason) = if member && !catalog.visible(path.host.id, global) {
                // A wider member annotation cannot supply a receiver in a
                // global where the containing interface is unavailable.
                (vec![], Some("receiver-not-exposed"))
            } else {
                path.bindings(catalog, Some(global))?
            };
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
            row["targets"] = json!(targets);
            self.locations
                .add(global, targets, path, self.rows.len(), reason);
            self.rows.push(row);
        }
        Ok(())
    }
}
