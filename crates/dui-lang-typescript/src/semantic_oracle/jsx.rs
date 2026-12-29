//! Resolve JSX tags from the checker's actual declaration/alias graph.
//! A cycle or the depth limit leaves the tag without external provenance.
use super::{
    binding::*,
    flow::{declaration, key},
    resolutions::{external, matches_paths},
    source::{Node, Source},
};
use dui_ports::CompilerExternalSymbol as Origin;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn package(path: &str) -> Option<String> {
    let path = path.replace('\\', "/");
    let (_, rest) = path.rsplit_once("/node_modules/")?;
    let mut parts = rest.split('/').filter(|s| !s.is_empty());
    let first = parts.next()?;
    if first.starts_with('@') {
        Some(format!("{first}/{}", parts.next()?))
    } else {
        Some(first.into())
    }
}

struct Origins<'s, 'a> {
    api: &'s Api<'a>,
    s: &'s Source,
    paths: &'s Value,
}
impl Origins<'_, '_> {
    fn node(&self, n: Id) -> Node {
        if n == 0 || self.s.nodes.contains_key(&n) {
            return self.s[n].clone();
        }
        let mut rows = self.api.call("nodes", 0, json!({"args":[n]}));
        serde_json::from_value(rows[0].take()).unwrap_or_default()
    }
    fn external_file(&self, path: &str) -> bool {
        if path.is_empty() {
            return false;
        }
        let sf = self.api.call("sourceFile", 0, json!({"path":path}));
        if sf.is_null() {
            external(path)
        } else {
            self.api.get("external", id(&sf["ref"])) == true
        }
    }
    fn external_module(&self, node: &Node) -> bool {
        let spec = &node.text;
        if spec.is_empty() {
            return false;
        }
        let owner = self.api.get("fileName", node.id);
        let k = (name(&owner).to_owned(), spec.clone());
        if let Some(v) = self.api.specifiers.borrow().get(&k) {
            return *v;
        }
        let sym = self.api.optional("symbol", node.id);
        let d = declaration(&sym);
        let answer = match name(&d["kind"]) {
            "SourceFile" => self.external_file(name(&d["path"])),
            "ModuleDeclaration" => true,
            _ => !spec.starts_with(['.', '/']) && !matches_paths(self.paths, spec),
        };
        self.api.specifiers.borrow_mut().insert(k, answer);
        answer
    }
    fn member(&self, node: &Node, depth: u8) -> Option<Origin> {
        let field = self.node(node.name).text;
        if field.is_empty() {
            return None;
        }
        let mut base = self.expression(node.expression, depth)?;
        base.symbol = if base.symbol == "*" {
            field
        } else {
            format!("{}.{}", base.symbol, field)
        };
        Some(base)
    }
    fn expression(&self, n: Id, depth: u8) -> Option<Origin> {
        if depth > 16 {
            return None;
        }
        let mut node = self.node(n);
        while matches!(
            node.kind.as_str(),
            "ParenthesizedExpression"
                | "AsExpression"
                | "SatisfiesExpression"
                | "NonNullExpression"
        ) {
            node = self.node(node.expression);
        }
        if node.kind == "PropertyAccessExpression" {
            if let Some(member) = self.member(&node, depth + 1) {
                return Some(member);
            }
        } else if node.kind != "Identifier" {
            return None;
        }
        self.symbol(&self.api.get("symbol", node.id), depth + 1)
    }
    fn symbol(&self, sym: &Value, depth: u8) -> Option<Origin> {
        if depth > 16 || sym.is_null() || self.api.get("unknown", id(&sym["ref"])) == true {
            return None;
        }
        let k = key(sym);
        if let Some(cached) = self.api.origins.borrow().get(&k) {
            return cached.clone();
        }
        self.api.origins.borrow_mut().insert(k, None);
        let handle = declaration(sym);
        let node = id(&self.api.get("resolve", handle["ref"].as_u64()?));
        if node == 0 {
            return None;
        }
        let result = self.declared(sym, handle, self.node(node), depth);
        self.api.origins.borrow_mut().insert(k, result.clone());
        result
    }
    fn declared(&self, sym: &Value, handle: &Value, node: Node, depth: u8) -> Option<Origin> {
        let kind = node.kind.as_str();
        let mut parent = self.node(node.parent);
        if matches!(
            kind,
            "ImportSpecifier" | "ImportClause" | "NamespaceImport" | "ExportSpecifier"
        ) {
            if kind != "ImportClause" {
                parent = self.node(parent.parent);
            }
            if kind == "ImportSpecifier" {
                parent = self.node(parent.parent);
            }
            let declaration = if kind == "ExportSpecifier" {
                "ExportDeclaration"
            } else {
                "ImportDeclaration"
            };
            let spec = if parent.kind == declaration {
                self.node(parent.module_specifier)
            } else {
                Node::default()
            };
            let export = match kind {
                "NamespaceImport" => "*".into(),
                "ImportClause" => "default".into(),
                _ => {
                    self.node(if node.property_name == 0 {
                        node.name
                    } else {
                        node.property_name
                    })
                    .text
                }
            };
            if !export.is_empty() && self.external_module(&spec) {
                return Some(Origin {
                    module: spec.text,
                    symbol: export,
                });
            }
            if kind == "NamespaceImport" {
                return None;
            }
            if kind == "ExportSpecifier" && (spec.text.is_empty() || export.is_empty()) {
                let local = self.api.get("local", node.id);
                if !local.is_null() {
                    return self.symbol(&local, depth + 1);
                }
            }
            let next = self.api.optional("nextAlias", id(&sym["ref"]));
            return self.symbol(&next, depth + 1);
        }
        let path = handle["path"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| name(&self.api.get("fileName", node.id)).to_owned());
        let outside = self.external_file(&path);
        if !outside && kind == "ExportAssignment" {
            return if node.is_export_equals {
                None
            } else {
                self.expression(node.expression, depth + 1)
            };
        }
        if !outside && kind == "VariableDeclaration" {
            return if parent.kind == "VariableDeclarationList"
                && parent.flags & self.s.const_flag != 0
            {
                self.expression(node.initializer, depth + 1)
            } else {
                None
            };
        }
        let symbol = sym["name"].as_str().filter(|s| !s.is_empty())?.to_owned();
        while parent.id != 0 {
            if parent.kind == "ModuleDeclaration" {
                let label = self.node(parent.name);
                if label.kind == "StringLiteral" && !label.text.is_empty() {
                    return Some(Origin {
                        module: label.text,
                        symbol,
                    });
                }
            }
            parent = self.node(parent.parent);
        }
        if outside {
            Some(Origin {
                module: package(&path)?,
                symbol,
            })
        } else {
            None
        }
    }
}

impl Source {
    pub fn jsx(&self, api: &Api<'_>, paths: &Value) -> BTreeMap<u32, Origin> {
        let mut result = BTreeMap::new();
        let tags: Vec<_> = self
            .order
            .iter()
            .filter_map(|&n| {
                if !matches!(
                    self[n].kind.as_str(),
                    "JsxOpeningElement" | "JsxSelfClosingElement"
                ) {
                    return None;
                }
                let tag = &self[self[n].tag_name];
                (tag.kind == "PropertyAccessExpression"
                    || (tag.kind == "Identifier"
                        && tag
                            .text
                            .as_bytes()
                            .first()
                            .is_some_and(|b| !b.is_ascii_lowercase())))
                .then_some(tag.id)
            })
            .collect();
        if tags.is_empty() {
            return result;
        }
        let origins = Origins {
            api,
            s: self,
            paths,
        };
        let symbols = api.call("symbols", 0, json!({"args":tags}));
        for (i, tag) in tags.into_iter().enumerate() {
            let member = if self[tag].kind == "PropertyAccessExpression" {
                origins.member(&self[tag], 0)
            } else {
                None
            };
            if let Some(origin) = member.or_else(|| origins.symbol(&symbols[i], 0))
                && origin.symbol != "*"
                && !origin.symbol.is_empty()
            {
                result.insert(self.positions.bytes[self.start(tag)] as u32, origin);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn last_external_package_and_paths_patterns_keep_scope_and_boundaries() {
        assert_eq!(
            package(r"C:\app\node_modules\x\node_modules\@scope\ui\a.d.ts").as_deref(),
            Some("@scope/ui")
        );
        assert_eq!(package("/node_modules/@scope/"), None);
        let paths = json!({"ui/*/view":[],"exact":[],"aba*aba":[]});
        assert!(matches_paths(&paths, "ui/x/view"));
        assert!(matches_paths(&paths, "exact"));
        assert!(!matches_paths(&paths, "exact/sub"));
        assert!(!matches_paths(&paths, "aba"));
    }
}
