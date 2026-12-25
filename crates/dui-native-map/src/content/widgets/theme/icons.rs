//! Icon themes carry source facts into individual slots. A control
//! that owns its icons can reset color and size independently of text.
use super::annotated::has_color;
use super::{F, Tree, has, merge, name, present, text, without, word};

fn written(args: &F, rules: &F, location: &F) -> Vec<F> {
    let Some(data) = rules.string("data") else {
        return vec![];
    };
    let mut source = F::object([("syntax", text("inline")), ("text", text(data))]);
    if present(location) {
        source.put("location", location.clone())
    }
    args.pairs()
        .iter()
        .filter(|(k, v)| k != "child" && present(v))
        .map(|(k, v)| {
            let mut fact = F::object([
                ("platform", rules.at("platform").clone()),
                ("path", text(&format!("{data}.{k}"))),
                ("value", v.clone()),
            ]);
            if has(rules.at("lengths"), k) {
                fact.put("unit", text("dp"))
            }
            fact.put("from", source.clone());
            fact
        })
        .collect()
}

fn facts(view: &F, rules: &F, location: &F) -> Vec<F> {
    let args = view.at("arguments");
    let said = merge(&without(args, &["data"]), args.at("data").at("arguments"));
    let mut facts = view.at("facts").items().to_vec();
    facts.extend(written(&said, rules, location));
    facts
}

fn base(look: &F, facts: Vec<F>) -> F {
    F::object([("look", look.clone()), ("facts", F::List(facts))])
}

impl Tree<'_> {
    pub fn usual_icons(&self) -> Option<F> {
        self.rules
            .at("icons")
            .field("usual")
            .map(|look| base(look, vec![]))
    }

    pub fn icons_inside(
        &self,
        view: &F,
        outer: &F,
        control: &F,
        slot: &str,
        location: &F,
    ) -> Option<F> {
        let rules = self.rules.field("icons")?;
        let class = name(view);
        let root = self.lookup(rules.at("roots"), class);
        if present(root) {
            return Some(base(
                root,
                facts(view.at("theme").at("icons"), rules, location),
            ));
        }
        let theme = self.lookup(rules.at("themes"), class);
        let outside = outer.at("facts").items();
        if present(theme) {
            let mut own = facts(view.at("iconTheme"), rules, location);
            if theme.at("merges") == &F::Bool(true) {
                let mut out = outer.clone();
                out.put("facts", F::List([outside, &own].concat()));
                return Some(out);
            }
            if !has_color(&own) {
                let defaults = F::object([("color", theme.at("color").clone())]);
                let mut items = written(&defaults, rules, location);
                items.append(&mut own);
                own = items
            }
            return Some(F::object([("facts", F::List(own))]));
        }
        let mut places = self.lookup(rules.at("classes"), class);
        if !present(places)
            && let (Some(look), Some(kind)) = (control.string("look"), control.string("kind"))
        {
            places = rules.at("controls").at(&format!("{look}/{kind}"))
        }
        if places == &F::Bool(true) || has(places, slot) {
            let kept = outside
                .iter()
                .filter(|v| !matches!(word(v.at("path")), "color" | "size"))
                .cloned()
                .collect();
            Some(F::object([("facts", F::List(kept))]))
        } else {
            present(outer).then(|| outer.clone())
        }
    }

    fn icons(&self, mut view: F, outer: &F) -> (F, Option<F>) {
        let rules = self.rules.at("icons");
        if !present(outer) || !present(rules) {
            return (view, None);
        }
        let args = view.at("arguments");
        if present(self.lookup(rules.at("themes"), name(&view))) {
            let mut out = without(&view, &["facts", "arguments"]);
            let mut icon = F::object([]);
            icon.assign("facts", view.field("facts"));
            icon.put("arguments", without(args, &["child"]));
            out.put("iconTheme", icon);
            if let Some(child) = args.field("child") {
                out.put("arguments", F::object([("child", child.clone())]))
            }
            return (out, None);
        }
        if !present(self.lookup(rules.at("icons"), name(&view))) {
            return (view, None);
        }
        let facts = view.at("facts").items();
        let said = |key: &str| {
            present(args.at(key))
                || facts
                    .iter()
                    .any(|f| word(f.at("path")) == key && present(f.at("value")))
        };
        let mut inherited = outer
            .at("facts")
            .items()
            .iter()
            .filter(|f| !said(word(f.at("path"))))
            .cloned()
            .collect::<Vec<_>>();
        let look = if said("color") || has_color(&inherited) {
            None
        } else {
            outer.field("look").cloned()
        };
        if !inherited.is_empty() {
            inherited.extend_from_slice(facts);
            view.put("facts", F::List(inherited))
        }
        (view, look)
    }

    pub fn dressed(&self, view: F, theme: &F, texts: &[F], icons: &F) -> F {
        let arranged = self.arrange(view, theme);
        let (colored, next) = self.colored(arranged, texts);
        let (node, look) = self.icons(colored, icons);
        let mut out = F::object([("node", node)]);
        out.assign("look", look.as_ref());
        if let Some(items) = next {
            out.put("texts", F::List(items))
        }
        out
    }
}
