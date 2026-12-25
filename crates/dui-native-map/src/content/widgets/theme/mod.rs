//! Theme scopes follow the widget hierarchy. A nested theme changes only
//! the traversal of its own subtree, including any composed control.
use super::{
    F, Tree, arguments, has, last, layout::present, list, mapped, merge, name, node, pushed, text,
    without, word,
};
use colors::{Reader, Scheme};
use look::Looks;

pub mod annotated;
pub mod colors;
mod compose;
mod icons;
pub mod look;
mod scope;
pub mod tint;
pub mod tonal;

fn written(value: &F) -> Option<String> {
    let hex = crate::foundation::color::color(value)?;
    Some(hex.strip_suffix("ff").unwrap_or(&hex).to_owned())
}

fn bytes(hex: &str) -> Option<[f64; 3]> {
    let channel = |i| {
        u8::from_str_radix(hex.get(i..i + 2)?, 16)
            .ok()
            .map(f64::from)
    };
    Some([channel(1)?, channel(3)?, channel(5)?])
}

fn filled(base: &F, overrides: &F) -> F {
    let mut out = merge(&F::Null, base);
    for (key, v) in overrides.pairs().iter().filter(|(_, v)| present(v)) {
        out.put(key, v.clone())
    }
    out
}

#[derive(Clone)]
struct Beside {
    data: F,
    looks: Vec<Scheme>,
    argument: Option<String>,
    unread: Vec<String>,
}

#[derive(Clone)]
struct Scope {
    theme: F,
    parts: F,
    looks: Vec<Scheme>,
    own: bool,
    beside: Option<Beside>,
}

fn paired(looks: &[Scheme]) -> F {
    let mut out = F::object([("colors", colors::pairs(looks))]);
    if let Some(s) = looks.first()
        && !s.mode.is_empty()
        && looks.iter().all(|other| other.mode == s.mode)
    {
        out.put("scheme", text(&s.mode))
    }
    out
}

impl Scope {
    fn part(&self, key: &str) -> &F {
        self.parts
            .field(key)
            .unwrap_or_else(|| self.theme.at(key).at("arguments"))
    }

    fn appearance(&self, rules: &F) -> Option<F> {
        if self.looks.is_empty() && self.beside.is_none() {
            return None;
        }
        let mut out = paired(&self.looks);
        out.assign(
            "icons",
            self.theme.field("iconTheme").filter(|v| present(v)),
        );
        if let Some(b) = &self.beside {
            let other = F::object([("look", rules.at("beside").at("look").clone())]);
            out.put("beside", merge(&other, &paired(&b.looks)))
        }
        Some(out)
    }
}

struct Themes<'a> {
    reader: Reader<'a>,
    rules: &'a F,
    by_part: F,
    platform: &'a str,
}

impl Tree<'_> {
    pub fn themed(&self, platform: &str, root: &F, looks: &Looks) -> F {
        let rules = self.rules.at("themes");
        if !present(rules) && !self.rules.has("composes") {
            return root.clone();
        }
        let mut by_part = F::object([]);
        for (name, part) in rules.at("parts").pairs() {
            if let Some(class) = part.string("by") {
                by_part.put(class, text(name))
            }
        }
        let themes = Themes {
            reader: Reader {
                rules: colors::rules(platform),
                tree: self,
                looks,
            },
            rules,
            by_part,
            platform,
        };
        let start = Scope {
            theme: F::Null,
            parts: F::object([]),
            looks: vec![],
            own: false,
            beside: None,
        };
        themes.visit(root, &start)
    }
}

fn facts<'a>(rule: &F, theme: &'a F) -> &'a F {
    rule.string("inside")
        .map_or(theme, |key| theme.at(key).at("arguments"))
}

fn take(out: &mut F, names: &F, source: &F) {
    for key in names.items().iter().filter_map(F::text) {
        if !out.has(key)
            && let Some(value) = source.field(key).filter(|v| present(v))
        {
            out.put(key, value.clone())
        }
    }
}

impl Themes<'_> {
    fn inherited(&self, rule: &F, scope: &Scope) -> F {
        let mut found = F::object([]);
        for key in list(rule.at("part")).iter().filter_map(F::text) {
            let part = self.rules.at("parts").at(key);
            let near = facts(part, scope.part(key));
            let far = facts(part, scope.theme.at(key).at("arguments"));
            take(
                &mut found,
                rule.field("takes").unwrap_or(part.at("gives")),
                near,
            );
            take(&mut found, rule.at("behind"), far)
        }
        take(&mut found, rule.at("app"), &scope.theme);
        if let Some(other) = &scope.beside {
            for (key, from) in rule.at("beside").pairs() {
                if let Some(value) = from
                    .text()
                    .and_then(|k| other.data.field(k))
                    .filter(|v| present(v))
                {
                    found.put(key, value.clone())
                }
            }
        }
        found
    }

    fn combine(&self, rule: &F, mut args: F, scope: &Scope) -> F {
        if !present(rule) {
            return args;
        }
        let mut above = self.inherited(rule, scope);
        if above.pairs().is_empty() {
            return args;
        }
        if let Some(key) = rule.string("holds")
            && let Some(holder) = args.field(key).filter(|v| v.has("type"))
        {
            for (name, v) in args.pairs() {
                if present(v) {
                    above.assign(name, None)
                }
            }
            let new = super::with_args(holder, filled(&above, holder.at("arguments")));
            args.put(key, new);
            return args;
        }
        filled(&above, &args)
    }

    fn visit(&self, view: &F, outer: &Scope) -> F {
        let tree = self.reader.tree;
        let mut out = compose::adapt(self.rules.at("adaptive"), view, &outer.theme)
            .unwrap_or_else(|| view.clone());
        let class = name(&out);
        let composed = tree.composed_arguments(self.platform, &out);
        let (args, entered, unknown) = self.enter(class, composed, outer);
        let scope = entered.as_ref().unwrap_or(outer);
        let args = self.combine(tree.lookup(self.rules.at("types"), class), args, scope);
        if let Some(theme) = scope.appearance(self.reader.rules) {
            out.put("theme", theme)
        }
        let mut visit = |child: &F| self.visit(child, scope);
        if out.has("arguments") || !args.pairs().is_empty() {
            out.put("arguments", arguments(&args, &mut visit))
        }
        for key in ["children", "content"] {
            if let Some(value) = out.field(key) {
                out.put(key, mapped(value, &mut visit))
            }
        }
        for key in unknown {
            pushed(&mut out, "unread", text(&key))
        }
        out
    }
}
