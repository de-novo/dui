//! Keep separate source records for overloads and merges. Reflection can
//! inspect a binding once, but cannot distinguish its call signatures.
use super::{
    Map, Set,
    records::{Inventory, pointer, text},
};
use crate::Result;
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Default)]
pub(super) struct Bindings {
    owners: Map<String, Owner>,
    mixins: Map<String, Set<String>>,
    members: Map<String, Vec<Member>>,
}

struct Owner {
    id: String,
    namespace: bool,
    callback: bool,
    window: bool,
    nested: Option<String>,
    aliases: Set<String>,
}

struct Member {
    id: String,
    name: String,
    kind: String,
    is_static: bool,
    unforgeable: bool,
}

// Web IDL §3.7 defines these properties without separate operation records.
// Point every derived name back to the declaration that introduces it.
pub(super) fn implicit_names(m: &Value) -> Result<Vec<&'static str>> {
    let mut names = Vec::new();
    if m["special"] == "stringifier" {
        names.push("toString");
    }
    if m["special"] == "getter" && m["arguments"][0]["idlType"]["idlType"] == "unsigned long" {
        names.push("@@iterator");
    }
    let kind = text(m, "type")?;
    match kind {
        "iterable" | "maplike" | "setlike" => {
            names.extend(["@@iterator", "entries", "keys", "values", "forEach"]);
            if kind != "iterable" {
                names.extend(["size", "has"]);
                if kind == "maplike" {
                    names.push("get");
                }
                if !m["readonly"]
                    .as_bool()
                    .ok_or("missing collection mutability")?
                {
                    names.extend([
                        "clear",
                        "delete",
                        if kind == "maplike" { "set" } else { "add" },
                    ]);
                }
            }
        }
        "async_iterable" => {
            names.extend(["@@asyncIterator", "values"]);
            match m["idlType"].as_array().map(Vec::len) {
                Some(1) => {}
                Some(2) => names.extend(["entries", "keys"]),
                _ => return Err("invalid asynchronous iterable".into()),
            }
        }
        _ => {}
    }
    Ok(names)
}

#[derive(Serialize, Ord, PartialOrd, Eq, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub(super) enum Place {
    Global,
    Static,
    Prototype,
    Instance,
}

#[derive(Serialize, Ord, PartialOrd, Eq, PartialEq)]
pub(super) struct Target {
    pub receiver: String,
    pub place: Place,
    pub name: String,
}

#[derive(Serialize)]
pub(super) struct Probe {
    #[serde(flatten)]
    pub target: Target,
    pub sources: Set<String>,
}

pub(super) fn attribute<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v["extAttrs"].as_array()?.iter().find(|a| a["name"] == key)
}

pub(super) fn aliases(decl: &Value) -> Result<Set<String>> {
    let mut names = Set::new();
    for key in ["LegacyFactoryFunction", "LegacyWindowAlias"] {
        let Some(attr) = attribute(decl, key) else {
            continue;
        };
        let rhs = &attr["rhs"];
        match text(rhs, "type")? {
            "identifier" => {
                names.insert(text(rhs, "value")?.to_owned());
            }
            "identifier-list" => {
                for name in rhs["value"].as_array().ok_or("invalid Window aliases")? {
                    names.insert(text(name, "value")?.to_owned());
                }
            }
            _ => return Err("invalid Window alias".into()),
        }
    }
    Ok(names)
}

// A member/partial without its own restriction inherits the target's globals.
fn permits_window(value: &Value, inherited: bool) -> Result<bool> {
    let Some(exposed) = attribute(value, "Exposed") else {
        return Ok(inherited);
    };
    let rhs = &exposed["rhs"];
    match text(rhs, "type")? {
        "*" => Ok(true),
        "identifier" => Ok(text(rhs, "value")? == "Window"),
        "identifier-list" => Ok(rhs["value"]
            .as_array()
            .ok_or("missing exposure globals")?
            .iter()
            .any(|v| v["value"] == "Window")),
        _ => Err("unrecognized exposure constraint".into()),
    }
}

fn arguments(index: &mut Inventory, id: &str, item: &Value) -> Result {
    for (i, arg) in item["arguments"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        index.add(
            format!("{id}/arguments/{i}"),
            "idl-argument",
            text(arg, "name")?,
            arg.clone(),
        )?;
    }
    Ok(())
}

impl Bindings {
    pub fn read(&mut self, index: &mut Inventory, path: &str, data: &Value) -> Result {
        for key in ["idlNames", "idlExtendedNames"] {
            let declarations = data["idlparsed"][key]
                .as_object()
                .ok_or("missing IDL map")?;
            for (name, value) in declarations {
                let id = format!("{path}#/idlparsed/{key}/{}", pointer(name));
                if key == "idlNames" {
                    self.declaration(index, &id, value)?;
                } else {
                    for (i, part) in value
                        .as_array()
                        .ok_or("invalid partial IDL")?
                        .iter()
                        .enumerate()
                    {
                        self.declaration(index, &format!("{id}/{i}"), part)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn declaration(&mut self, index: &mut Inventory, id: &str, decl: &Value) -> Result {
        let kind = text(decl, "type")?;
        let owner = text(decl, if kind == "includes" { "target" } else { "name" })?;
        index.add(
            id.to_owned(),
            "idl-declaration",
            owner,
            json!({
                "kind":kind,"partial":decl["partial"],"inherits":decl["inheritance"],
                "includes":decl["includes"],"extAttrs":decl["extAttrs"],"href":decl["href"],
                "idlType":decl["idlType"]
            }),
        )?;
        if kind == "includes" {
            self.mixins
                .entry(text(decl, "includes")?.to_owned())
                .or_default()
                .insert(owner.to_owned());
            return Ok(());
        }
        arguments(index, id, decl)?;
        for (i, v) in decl["values"].as_array().into_iter().flatten().enumerate() {
            index.add(
                format!("{id}/values/{i}"),
                "idl-enum-value",
                v["value"].as_str().ok_or("invalid enum value")?,
                json!({"owner":owner, "href":v["href"]}),
            )?;
        }
        let partial = decl["partial"] == true;
        let mixin = kind == "interface mixin";
        let window = permits_window(decl, partial || mixin)?;
        if !partial && matches!(kind, "interface" | "namespace" | "callback interface") {
            let nested = attribute(decl, "LegacyNamespace")
                .map(|a| text(&a["rhs"], "value"))
                .transpose()?
                .map(str::to_owned);
            let binding = Owner {
                id: id.to_owned(),
                namespace: kind == "namespace",
                callback: kind == "callback interface",
                window: window && attribute(decl, "LegacyNoInterfaceObject").is_none(),
                nested,
                aliases: aliases(decl)?,
            };
            if self.owners.insert(owner.to_owned(), binding).is_some() {
                return Err(format!("duplicate IDL owner {owner}").into());
            }
        }
        for (i, m) in decl["members"].as_array().into_iter().flatten().enumerate() {
            let member_id = format!("{id}/members/{i}");
            let member_kind = text(m, "type")?;
            let name = m["name"].as_str().unwrap_or("");
            index.add(
                member_id.clone(),
                &format!("idl-{member_kind}"),
                name,
                json!({"owner":owner,"declaration":id,"signature":m}),
            )?;
            arguments(index, &member_id, m)?;
            if !window || !permits_window(m, true)? {
                continue;
            }
            let mut names = implicit_names(m)?;
            if member_kind == "constructor" {
                names.push(owner);
            }
            if !name.is_empty() && matches!(member_kind, "attribute" | "operation" | "const") {
                names.push(name);
            }
            for name in names {
                self.members
                    .entry(owner.to_owned())
                    .or_default()
                    .push(Member {
                        id: member_id.clone(),
                        name: name.to_owned(),
                        kind: member_kind.to_owned(),
                        is_static: m["special"] == "static",
                        unforgeable: attribute(m, "LegacyUnforgeable").is_some(),
                    });
            }
        }
        Ok(())
    }

    pub fn probes(&self) -> Result<Vec<Probe>> {
        let mut targets = Map::<Target, Set<String>>::new();
        let mut add = |receiver: &str, place, name: &str, id: &str| {
            targets
                .entry(Target {
                    receiver: receiver.to_owned(),
                    place,
                    name: name.to_owned(),
                })
                .or_default()
                .insert(id.to_owned());
        };
        for (name, owner) in &self.owners {
            if !owner.window {
                continue;
            }
            for alias in &owner.aliases {
                add("", Place::Global, alias, &owner.id);
            }
            let receiver = if let Some(namespace) = &owner.nested {
                add(namespace, Place::Static, name, &owner.id);
                format!("{namespace}.{name}")
            } else {
                add("", Place::Global, name, &owner.id);
                name.clone()
            };
            let mixins = self
                .mixins
                .iter()
                .filter(|(_, receivers)| receivers.contains(name))
                .map(|(key, _)| key);
            for source in std::iter::once(name).chain(mixins) {
                for m in self.members.get(source).into_iter().flatten() {
                    // Overloads share the interface object, including constructors
                    // in partial declarations and nested namespaces.
                    if m.kind == "constructor" {
                        if let Some(namespace) = &owner.nested {
                            add(namespace, Place::Static, name, &m.id);
                        } else {
                            add("", Place::Global, name, &m.id);
                        }
                        continue;
                    }
                    // A callback interface exposes its constants, without a
                    // prototype or a binding for the callback's operation.
                    if owner.callback {
                        if m.kind == "const" {
                            add(&receiver, Place::Static, &m.name, &m.id);
                        }
                        continue;
                    }
                    let place = if owner.namespace || m.is_static {
                        Place::Static
                    } else if name == "Window" {
                        Place::Global
                    } else if m.unforgeable {
                        Place::Instance
                    } else {
                        Place::Prototype
                    };
                    add(&receiver, place, &m.name, &m.id);
                    if m.kind == "const" && !owner.namespace {
                        add(&receiver, Place::Static, &m.name, &m.id);
                    }
                }
            }
        }
        if targets.is_empty() {
            return Err("no Window bindings in Webref input".into());
        }
        Ok(targets
            .into_iter()
            .map(|(target, sources)| Probe { target, sources })
            .collect())
    }
}
