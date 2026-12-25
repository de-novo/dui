//! A page contributes navigation facts to descendant bars. Absent facts
//! stay distinct from a known first page or a known untitled predecessor.
use super::{F, Tree, layout::present, merge, name, node, text, with_args, without, word};
use serde_json::{Value, json};

const FACTS: [&str; 5] = [
    "canPop",
    "isFirst",
    "title",
    "previousTitle",
    "fullscreenDialog",
];

fn flag(obj: &F, key: &str) -> bool {
    obj.at(key) == &F::Bool(true)
}

fn route_facts(args: &F, rule: &F) -> F {
    let mut facts = F::object([
        ("isPage", F::Bool(flag(rule, "isPage"))),
        ("isTitled", F::Bool(flag(rule, "isTitled"))),
        ("isDialog", F::Bool(flag(args, "fullscreenDialog"))),
    ]);
    if present(args.at("canPop")) {
        facts.put("canPop", args.at("canPop").clone())
    } else if let F::Bool(first) = args.at("isFirst") {
        facts.put("canPop", F::Bool(!first))
    }
    for k in ["title", "previousTitle"] {
        facts.assign(k, args.field(k))
    }
    facts
}

impl Tree<'_> {
    fn top_page(&self, pages: &[F], rules: &F) -> Option<F> {
        let (top, earlier) = pages.split_last()?;
        let title = earlier
            .last()
            .filter(|v| flag(self.lookup(rules.at("routes"), name(v)), "isTitled"))
            .and_then(|v| v.at("arguments").field("title"))
            .filter(|v| v.text() != Some(""))
            .unwrap_or(&F::Null);
        let known = F::object([
            ("canPop", F::Bool(!earlier.is_empty())),
            ("previousTitle", title.clone()),
        ]);
        Some(with_args(top, merge(&known, top.at("arguments"))))
    }

    pub(super) fn route(&self, item: &F) -> Option<F> {
        let rules = self.rules.field("routeBars")?;
        let class = name(item);
        let given = item.at("arguments");
        if let Some(k) = self.lookup(rules.at("stacks"), class).text() {
            let pages = given.at(k).items();
            if !pages.is_empty() && pages.iter().all(|v| v.has("type")) {
                let mut out = with_args(item, without(given, &[k]));
                let mut children = vec![self.top_page(pages, rules)?];
                children.extend_from_slice(item.at("children").items());
                out.put("children", F::List(children));
                return Some(out);
            }
        }
        let mut env = merge(item.at("environment"), &F::Null);
        let route = self.lookup(rules.at("routes"), class);
        let mut out = item.clone();
        if route.is_object() {
            env.put("route", route_facts(given, route));
            if flag(route, "isSheet") {
                env.put("isInSheet", F::Bool(true))
            }
            out.put("arguments", without(given, &FACTS))
        } else if self.includes(rules.at("resting"), class) {
            env.put("isResting", F::Bool(true))
        } else {
            let drawers = self.lookup(rules.at("scaffolds"), class);
            if !drawers.is_object() {
                return None;
            }
            let mut values = F::object([]);
            for (k, v) in drawers.pairs() {
                values.put(k, F::Bool(present(given.at(v.text()?))))
            }
            env.put("drawers", values)
        }
        out.put("environment", env);
        Some(out)
    }

    pub fn implied(&self, item: &F) -> Option<(F, Value)> {
        let rule = self.lookup(self.rules.at("routeBars").at("bars"), name(item));
        if !rule.is_object() {
            return None;
        }
        let env = item.at("environment");
        let mut bar = Bar {
            item,
            rule,
            env,
            args: merge(item.at("arguments"), &F::Null),
            numbers: merge(item.at("gives").at("numbers"), &F::Null),
            error: item.string("unknown").map(str::to_owned),
            language: Value::Null,
        };
        bar.leading();
        bar.complete();
        Some(bar.finish())
    }
}

struct Bar<'a> {
    item: &'a F,
    rule: &'a F,
    env: &'a F,
    args: F,
    numbers: F,
    error: Option<String>,
    language: Value,
}

fn part(class: &F) -> F {
    F::object([("type", class.clone())])
}

impl Bar<'_> {
    fn missing(&mut self, msg: &str) {
        self.error.get_or_insert_with(|| {
            format!(
                "{} shows {msg}, and the facts do not include that",
                name(self.item)
            )
        });
    }

    fn cancel(&mut self, rule: &F) {
        let label = rule.at("word");
        let reply =
            crate::content::localize(&json!({"action":"say","state":self.env,"label":label}))
                .unwrap_or_default();
        self.language = reply["language"].clone();
        let mut button = node(
            name(rule),
            F::object([(
                "child",
                text(reply["result"]["word"].as_str().unwrap_or_default()),
            )]),
        );
        button.put(
            "gives",
            F::object([("variant", rule.at("variant").clone())]),
        );
        self.args.put("leading", button)
    }

    fn leading(&mut self) {
        let rule = self.rule;
        let route = self.env.at("route");
        let parts = rule.at("parts");
        let below = rule.string("below").unwrap_or_default();
        let leading = rule.string("leading").unwrap_or_default();
        let back = || part(parts.at("back"));
        let implied = |numbers: &mut F| numbers.put("implied-back", F::numeric(1.));
        if present(self.args.at("leading")) || self.args.at(leading) == &F::Bool(false) {
            self.args.assign(below, None)
        } else if flag(self.env.at("drawers"), "drawer") && parts.has("drawer") {
            self.args.put("leading", part(parts.at("drawer")))
        } else if !route.has("canPop") {
            if present(self.args.at(below)) {
                implied(&mut self.numbers)
            } else if route.is_object() || flag(&self.args, leading) {
                self.missing("a way back when a page lies below it")
            }
        } else if !flag(route, "canPop") {
            self.args.assign(below, None)
        } else if let Some(cancel) = rule.field("cancel") {
            if flag(route, "isDialog") && flag(route, "isPage") {
                self.args.assign(below, None);
                self.cancel(cancel)
            } else if flag(self.env, "isInSheet") {
                self.args.assign(below, None)
            } else {
                implied(&mut self.numbers);
                if present(self.args.at(below)) {
                    return;
                }
                if flag(route, "isTitled") && present(route.at("previousTitle")) {
                    self.args.put(below, route.at("previousTitle").clone())
                } else {
                    self.args.put("leading", back());
                    if flag(route, "isTitled") && !route.has("previousTitle") {
                        self.missing("the title of the page below it")
                    }
                }
            }
        } else {
            self.args.put(
                "leading",
                if flag(route, "isDialog") {
                    part(parts.at("close"))
                } else {
                    back()
                },
            )
        }
    }

    fn complete(&mut self) {
        let rule = self.rule;
        let route = self.env.at("route");
        if let [label, toggle] = rule.at("title").items()
            && let (Some(k), Some(toggle)) = (label.text(), toggle.text())
        {
            if !present(self.args.at(k)) && self.args.at(toggle) != &F::Bool(false) {
                if flag(route, "isTitled") && present(route.at("title")) {
                    self.args.put(k, route.at("title").clone())
                } else if *route == F::Null && flag(&self.args, toggle) {
                    self.missing("the title of its route")
                }
            }
            self.args.assign(toggle, None)
        }
        if let Some(k) = rule.string("actions")
            && self.args.at("actions").items().is_empty()
            && self.args.at(k) != &F::Bool(false)
            && flag(self.env.at("drawers"), "endDrawer")
        {
            self.args.put(
                "actions",
                F::List(vec![part(rule.at("parts").at("endDrawer"))]),
            )
        }
        if let Some(k) = rule.string("rests")
            && flag(self.env, "isResting")
            && self.args.at(k) != &F::Bool(false)
        {
            self.numbers.put("resting", F::numeric(1.))
        }
        for key in ["leading", "actions", "rests"] {
            if let Some(k) = rule.string(key) {
                self.args.assign(k, None)
            }
        }
    }

    fn finish(mut self) -> (F, Value) {
        let mut out = self.item.clone();
        if let Some(msg) = self.error {
            out.put("unknown", F::Text(msg))
        }
        if !self.numbers.pairs().is_empty() {
            out.put(
                "gives",
                merge(
                    self.item.at("gives"),
                    &F::object([("numbers", self.numbers)]),
                ),
            )
        }
        if let Some(rule) = self.rule.field("collapses")
            && rule.string("in") == Some(word(self.env.at("orientation")))
            && let (Some(from), Some(to)) = (rule.string("from"), rule.string("to"))
        {
            if !present(self.args.at(to)) && present(self.args.at(from)) {
                self.args.put(to, self.args.at(from).clone())
            }
            self.args.assign(from, None);
            out.put("type", rule.at("type").clone())
        }
        out.put("arguments", self.args);
        (out, self.language)
    }
}
