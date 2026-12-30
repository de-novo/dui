use super::*;
use std::ptr::eq;

fn condition<'a>(stmt: &'a V, key: &str) -> Option<&'a V> {
    list(&stmt["conditions"]).iter().find_map(|entry| {
        let mut pattern = &entry["pattern"];
        while let Some(sub) = pattern.get("sub_pattern") {
            pattern = sub
        }
        (kind(pattern) == "pattern_named" && name(pattern) == key).then(|| &entry["initializer"])
    })
}
fn binding<'a>(items: impl Iterator<Item = &'a V>, key: &str) -> Option<(&'a V, &'a V)> {
    for stmt in items {
        if kind(stmt) == "guard_stmt"
            && let Some(expr) = condition(stmt, key)
        {
            return Some((stmt, expr));
        }
        if kind(stmt) != "pattern_binding_decl" {
            continue;
        }
        for entry in list(&stmt["pattern_entries"]) {
            let pat = &entry["pattern"];
            let named = pat.get("sub_pattern").unwrap_or(pat);
            if kind(named) == "pattern_named" && name(named) == key {
                return Some((
                    stmt,
                    entry
                        .get("processed_init")
                        .unwrap_or(&entry["original_init"]),
                ));
            }
        }
    }
    None
}
fn start(v: &V) -> Option<u64> {
    v["range"]["start"].as_u64()
}
fn root(mut v: &V, key: &str) -> bool {
    v = bare(v);
    while kind(v) == "member_ref_expr" {
        v = bare(&v["base"])
    }
    kind(v) == "declref_expr" && usr(v).is_empty() && v["decl"]["base_name"] == key
}
struct Scope<'a> {
    block: &'a V,
    stmt: &'a V,
    init: &'a V,
}
struct Change<'a> {
    field: Option<String>,
    source: &'a V,
    pos: Option<u64>,
}
impl Program<'_> {
    pub(super) fn initial<'a>(&self, var: &'a V) -> Option<&'a V>
    where
        Self: 'a,
    {
        if var["let"] == true
            && !list(&var["attrs"])
                .iter()
                .any(|a| kind(a) == "property_wrapper_attr")
        {
            let parent = self.parent(var)?;
            let items = ["members", "items", "elements"]
                .into_iter()
                .map(|k| list(&parent[k]))
                .find(|a| a.iter().any(|v| eq(v, var)))?;
            let flat = items.iter().flat_map(|v| {
                if kind(v) == "top_level_code_decl" {
                    list(&v["body"]["elements"])
                } else {
                    std::slice::from_ref(v)
                }
            });
            return binding(flat, name(var)).map(|(_, expr)| expr);
        }
        if var["readImpl"] != "getter" {
            return None;
        }
        let getter = list(&var["accessors"]).iter().find(|a| a["get"] == true)?;
        let [only] = list(&getter["body"]["elements"]) else {
            return None;
        };
        let v = if kind(only) == "return_stmt" {
            &only["result"]
        } else {
            only
        };
        bare(v).get("range").map(|_| v)
    }
    fn scope<'a>(&'a self, node: &'a V, key: &str) -> Option<Scope<'a>> {
        let mut inner = node;
        while let Some(up) = self.parent(inner) {
            let params = &up["params"];
            if params
                .as_array()
                .map_or_else(|| list(&params["params"]), Vec::as_slice)
                .iter()
                .any(|p| name(p) == key)
            {
                return None;
            }
            if kind(up) == "if_stmt"
                && eq(&up["then_stmt"], inner)
                && let Some(init) = condition(up, key)
            {
                return Some(Scope {
                    block: inner,
                    stmt: up,
                    init,
                });
            }
            if kind(up) == "brace_stmt" {
                let before = list(&up["elements"]).iter().filter(|v| {
                    !eq(*v, inner) && start(v).zip(start(node)).is_none_or(|(a, b)| a < b)
                });
                if let Some((stmt, init)) = binding(before, key) {
                    return Some(Scope {
                        block: up,
                        stmt,
                        init,
                    });
                }
            }
            inner = up;
        }
        None
    }
    fn is_read(&self, node: &V) -> bool {
        let mut parent = self.parent(node);
        while let Some(v) = parent
            && v.get("sub_expr").is_some()
            && let Some(up) = self.parent(v)
        {
            parent = Some(up)
        }
        parent.is_some_and(|v| kind(v) == "member_ref_expr" && self.role(usr(v)) == "output")
    }
    pub(super) fn shared(&self, key: &str) -> bool {
        self.nodes.iter().any(|v| {
            (kind(v).ends_with("_ref_expr") || kind(v) == "declref_expr")
                && usr(v) == key
                && !self.is_read(v)
        })
    }
    fn object_use<'a>(&'a self, node: &'a V, block: &V) -> Result<Option<Change<'a>>, V> {
        let mut current = node;
        while let Some(up) = self.parent(current) {
            if eq(up, block) {
                break;
            }
            let dest = bare(&up["dest"]);
            if kind(up) == "assign_expr"
                && kind(dest) == "member_ref_expr"
                && eq(bare(&dest["base"]), node)
            {
                return Ok(None);
            }
            if kind(up) == "call_expr" {
                let c = Call::new(up);
                if eq(bare(c.on), node) {
                    if self.role(c.symbol) == "set"
                        && list(&block["elements"]).iter().any(|v| eq(bare(v), up))
                    {
                        return Ok(Some(Change {
                            field: self.value(c.arg(1))?.as_str().map(str::to_owned),
                            source: c.arg(0),
                            pos: start(node),
                        }));
                    }
                    break;
                }
            }
            current = up;
        }
        Ok(Some(Change {
            field: None,
            source: node,
            pos: start(node),
        }))
    }
    fn changes<'a>(
        &'a self,
        v: &'a V,
        block: &V,
        key: &str,
        object: bool,
        top: bool,
        out: &mut Vec<Change<'a>>,
    ) -> Result<(), V> {
        let target = match kind(v) {
            "assign_expr" => Some(&v["dest"]),
            "inout_expr" => Some(&v["sub_expr"]),
            _ => None,
        };
        if let Some(dest) = target.filter(|d| root(d, key)) {
            let dest = bare(dest);
            let direct = top
                && kind(v) == "assign_expr"
                && kind(dest) == "member_ref_expr"
                && kind(bare(&dest["base"])) == "declref_expr";
            let field = if self.image {
                &self.rules["inputs"][usr(dest)]
            } else {
                &self.rule(usr(dest))["field"]
            };
            out.push(Change {
                field: field.as_str().filter(|_| direct).map(str::to_owned),
                source: &v["src"],
                pos: start(dest).or_else(|| start(v)),
            })
        }
        if object
            && kind(v) == "declref_expr"
            && root(v, key)
            && !self.is_read(v)
            && let Some(change) = self.object_use(v, block)?
        {
            out.push(change)
        }
        for child in children(v) {
            self.changes(child, block, key, object, false, out)?
        }
        Ok(())
    }
    pub(super) fn local(&self, node: &V, place: &str) -> Read {
        let key = text(&node["decl"]["base_name"]);
        let Some(scope) = self.scope(node, key).filter(|s| !s.init.is_null()) else {
            return Err(at(
                format!("{key} at {place} is given when the app runs"),
                place,
            ));
        };
        let mut value = self.value(scope.init)?;
        let object = self.image && value.get("filter").is_some();
        let mut changes = vec![];
        for v in list(&scope.block["elements"]) {
            if !eq(v, scope.stmt) {
                self.changes(
                    if object { bare(v) } else { v },
                    scope.block,
                    key,
                    object,
                    true,
                    &mut changes,
                )?
            }
        }
        for change in changes {
            let Some(field) = change.field.filter(|_| {
                value.is_object() && change.pos.zip(start(node)).is_some_and(|(a, b)| a < b)
            }) else {
                return Err(at(
                    format!("{key} at {place} changes while the app runs"),
                    place,
                ));
            };
            let source = self.value(change.source)?;
            if object {
                images::put(&mut value, &field, source);
            } else {
                value[field] = source;
            }
        }
        Ok(value)
    }
}
