//! Choose the overload from declared names and observed types. Return only
//! references so fitting never serializes the caller's source or callbacks.
use super::*;

struct Fields<'a>(Vec<&'a str>);
impl Fields<'_> {
    fn has(&self, name: &str) -> bool {
        self.0.contains(&name)
    }
    fn nested<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a str> {
        let prefix = format!("{name}.");
        self.0
            .iter()
            .copied()
            .filter(move |s| s.starts_with(&prefix))
    }
    fn whole(&self, kind: &str) -> Option<&str> {
        let suffix = format!(".{kind}");
        self.0
            .iter()
            .copied()
            .find(|s| *s == kind || s.ends_with(&suffix))
    }
    fn add(&self, out: &mut F, name: &str, node: &F) -> Option<()> {
        let reference = node.field("id")?;
        if flag(node, "problem") {
            out.put(name, reference.clone());
            return Some(());
        }
        let kind = node
            .string("kind")
            .or_else(|| inputs::shapes::hex(&node.at("channels").to_json()).map(|_| "color"));
        let known = self.has(name);
        if !known && let Some(kind) = kind {
            let qualified = format!("{name}.{kind}");
            if self.has(&qualified) {
                out.put(&qualified, reference.clone());
                return Some(());
            }
        }
        let reads = self.nested(name).next().is_some();
        let expand = if known {
            kind.is_none() && reads
        } else {
            kind.is_some() || reads
        };
        if expand && flag(node, "structure") {
            for (key, child) in node.at("members").pairs() {
                self.add(out, &format!("{name}.{key}"), child)?;
            }
        } else {
            let mut members = self.nested(name);
            let field = match (known, flag(node, "record"), members.next(), members.next()) {
                (false, false, Some(single), None) => single,
                _ => name,
            };
            out.put(field, reference.clone());
        }
        Some(())
    }
    fn font(&self, members: &F) -> F {
        let mut out = F::object([]);
        let size = if self.has("size") || !self.has("pointSize") {
            "size"
        } else {
            "pointSize"
        };
        out.assign(size, members.at("size").field("id"));
        for (name, child) in members.pairs() {
            if !matches!(name.as_str(), "size" | "boldWeight" | "textStyle") {
                out.put(name, child.at("id").clone());
            }
        }
        if self.has("boldWeight") {
            out.assign("boldWeight", members.at("boldWeight").field("id"));
        }
        out
    }
    fn fit(&self, node: &F) -> Option<F> {
        let members = node.at("members");
        let kind = node.string("kind");
        let whole = kind.and_then(|k| self.whole(k));
        let mut out = F::object([]);
        if !flag(node, "record") {
            out.put(whole?, node.field("id")?.clone());
            return Some(F::object([("fields", out)]));
        }
        if let [(name, lone)] = members.pairs()
            && lone.string("kind") == Some("font")
            && !self
                .0
                .iter()
                .any(|field| field.split('.').next() == Some(name.as_str()))
        {
            return self.fit(lone);
        }
        let font = kind == Some("font");
        if font {
            out = self.font(members);
        } else if let Some(name) =
            whole.or_else(|| kind.filter(|k| self.nested(k).next().is_some()))
        {
            self.add(&mut out, name, node)?;
        } else {
            for (name, arg) in members.pairs() {
                self.add(&mut out, name, arg)?;
            }
        }
        Some(F::object([
            ("fields", out),
            ("metrics", F::Bool(self.has("ascentOverride"))),
            ("style", F::Bool(font && members.has("textStyle"))),
        ]))
    }
}

pub(super) fn select(v: &F) -> Option<F> {
    let names = Fields(v.at("known").items().iter().filter_map(F::text).collect());
    if flag(v, "unit") {
        return (names.has("length") && flag(v, "short"))
            .then_some(F::object([("length", F::Bool(true))]));
    }
    names.fit(v.at("root"))
}
