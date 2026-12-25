use super::{
    Beside, F, Scheme, Scope, Themes, facts, filled, has, merge, name, node, present, without, word,
};

type Entry = (F, Option<Scope>, Vec<String>);

fn defaults(mut theme: F, rules: &F) -> F {
    for (key, rule) in rules.pairs() {
        let Some(by) = rule.string("by") else {
            continue;
        };
        if let Some(value) = rule.at("of").field(word(theme.at(by)))
            && (!present(theme.at(key)) || Some(word(theme.at(key))) == rule.string("same"))
        {
            theme.put(key, value.clone())
        }
    }
    theme
}

fn data(value: &F, base: &F) -> F {
    if name(value).ends_with(".copyWith") {
        filled(base, value.at("arguments"))
    } else {
        merge(&F::Null, value.at("arguments"))
    }
}

fn read(looks: &[Scheme]) -> &[String] {
    looks.first().map_or(&[], |s| s.read.as_slice())
}

impl Themes<'_> {
    fn taken(&self, name: &str) -> bool {
        self.rules.at("types").pairs().iter().any(|(_, r)| {
            r.at("beside")
                .pairs()
                .iter()
                .any(|(_, v)| v.text() == Some(name))
        })
    }

    fn known(&self, key: &str, value: &F) -> bool {
        let defaults = self.rules.at("defaults");
        self.rules.at("parts").has(key)
            || has(self.rules.at("everywhere"), key)
            || self.rules.at("usual").field(key) == Some(value)
            || defaults.has(key)
            || defaults
                .pairs()
                .iter()
                .any(|(_, v)| v.string("by") == Some(key))
    }

    fn read(&self, root: &F, value: &F, scope: &Scope, around: &[Scheme]) -> (F, Vec<Scheme>) {
        let theme = if let Some(alias) = root.string("as") {
            merge(&scope.theme, &F::object([(alias, value.clone())]))
        } else {
            defaults(data(value, &scope.theme), self.rules.at("defaults"))
        };
        let looks = if around.is_empty() {
            self.reader
                .read(&theme, name(value), None)
                .into_iter()
                .collect()
        } else {
            around
                .iter()
                .filter_map(|s| self.reader.read(&theme, name(value), Some(s)))
                .collect()
        };
        (theme, looks)
    }

    fn app(&self, root: &F, args: F, outer: &Scope) -> Entry {
        let regular = root.string("data").unwrap_or_default();
        let dark = root.string("dark").unwrap_or_default();
        let mode = root.string("mode").unwrap_or_default();
        let chosen = word(args.at(mode));
        let alternative = args.field(dark).filter(|v| v.has("type"));
        let key = if chosen == "dark" && alternative.is_some() {
            dark
        } else {
            regular
        };
        let usual = root.string("usual").map(|class| node(class, F::object([])));
        let Some(value) = args
            .field(key)
            .filter(|v| present(v))
            .or(usual.as_ref())
            .filter(|v| v.has("type"))
        else {
            return (args, None, vec![]);
        };
        if root.has("beside") {
            return self.beside(key, value, &args, outer);
        }
        let (theme, mut looks) = self.read(root, value, outer, &outer.looks);
        let mut unknown = theme
            .pairs()
            .iter()
            .filter(|(k, v)| !read(&looks).contains(k) && !self.known(k, v))
            .map(|(k, _)| k.clone())
            .collect::<Vec<_>>();
        let mut accepted = true;
        if !matches!(chosen, "light" | "dark")
            && let Some(second) = alternative
        {
            let (other, more) = self.read(root, second, outer, &[]);
            let skip = read(&looks)
                .iter()
                .chain(read(&more))
                .map(String::as_str)
                .collect::<Vec<_>>();
            accepted = without(&theme, &skip).to_json() == without(&other, &skip).to_json();
            looks.extend(more)
        }
        let beside = outer
            .beside
            .clone()
            .or_else(|| self.reader.inside(&theme, &looks));
        let held = beside.as_ref().and_then(|b| b.argument.as_deref());
        unknown.retain(|s| Some(s.as_str()) != held);
        for k in &mut unknown {
            *k = if root.string("as") == Some(k.as_str()) {
                key.to_owned()
            } else {
                format!("{key}.{k}")
            }
        }
        if let (Some(b), Some(alias)) = (&beside, held) {
            unknown.extend(
                b.unread
                    .iter()
                    .filter(|k| !self.taken(k))
                    .map(|k| format!("{key}.{alias}.{k}")),
            )
        }
        let rest = if accepted {
            without(&args, &[regular, dark, mode])
        } else {
            without(&args, &[key])
        };
        let scope = Scope {
            theme,
            looks,
            parts: outer.parts.clone(),
            own: true,
            beside,
        };
        (rest, Some(scope), unknown)
    }

    fn beside(&self, key: &str, value: &F, args: &F, outer: &Scope) -> Entry {
        let old = outer.beside.as_ref();
        let theme = data(value, old.map_or(&F::Null, |b| &b.data));
        let around = old
            .filter(|_| name(value).ends_with(".copyWith"))
            .map_or(&[][..], |b| &b.looks[..]);
        let (looks, read) = self.reader.beside(&theme, around);
        let unknown = value
            .at("arguments")
            .pairs()
            .iter()
            .filter(|(k, _)| !read.contains(k) && !self.taken(k))
            .map(|(k, _)| format!("{key}.{k}"))
            .collect();
        let mut scope = outer.clone();
        if !scope.own {
            scope.looks = self.reader.outside(&theme, &looks)
        }
        scope.beside = Some(Beside {
            data: theme,
            looks,
            argument: None,
            unread: vec![],
        });
        (without(args, &[key]), Some(scope), unknown)
    }

    pub(super) fn enter(&self, class: &str, args: F, outer: &Scope) -> Entry {
        let tree = self.reader.tree;
        let root = tree.lookup(self.rules.at("roots"), class);
        if present(root) {
            return self.app(root, args, outer);
        }
        let base = class.strip_suffix(".merge");
        let Some(part) = tree.lookup(&self.by_part, base.unwrap_or(class)).text() else {
            return (args, None, vec![]);
        };
        let rule = self.rules.at("parts").at(part);
        let names = if let Some(key) = rule.string("inside") {
            vec![key]
        } else {
            rule.at("gives")
                .items()
                .iter()
                .filter_map(F::text)
                .collect()
        };
        let (rest, mut theme) = if args.at("data").has("type") {
            (
                without(&args, &["data"]),
                args.at("data").at("arguments").clone(),
            )
        } else {
            let mut theme = F::object([]);
            for key in &names {
                theme.assign(key, args.field(key))
            }
            (without(&args, &names), theme)
        };
        if base.is_some() {
            theme = filled(outer.part(part), &theme)
        }
        let unknown = facts(rule, &theme)
            .pairs()
            .iter()
            .filter(|(k, _)| !has(rule.at("gives"), k))
            .map(|(k, _)| format!("data.{k}"))
            .collect();
        let mut scope = outer.clone();
        scope.parts.put(part, theme);
        (rest, Some(scope), unknown)
    }
}
