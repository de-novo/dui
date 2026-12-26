//! Flutter route metadata and implied chrome. Widget values are handles,
//! including a title from an enclosing route. Only the host can speak a word.
use super::*;

pub(super) fn facts(v: &F) -> F {
    let route = v.at("route");
    let mut out = F::object([
        ("isPage", F::Bool(flag(route, "isPage"))),
        ("isTitled", F::Bool(flag(route, "isTitled"))),
        ("isDialog", F::Bool(flag(v, "fullscreenDialog"))),
    ]);
    if let Some(can_pop) = given(v, "canPop") {
        out.put("canPop", can_pop.clone());
    } else if let F::Bool(first) = v.at("isFirst") {
        out.put("canPop", F::Bool(!first));
    }
    out
}

#[derive(Default)]
struct Bar<'a> {
    remove: Vec<&'a str>,
    insert: Vec<(&'a str, F)>,
    issue: Option<&'static str>,
    implied: bool,
    cancel: bool,
}
impl<'a> Bar<'a> {
    fn leading(&mut self, v: &'a F) {
        let bar = v.at("bar");
        let route = v.at("route");
        let args = v.at("args");
        let below = bar.string("below").unwrap_or("undefined");
        let flag_key = bar.string("leading").unwrap_or("undefined");
        let parts = bar.at("parts");
        let button = |which: &str| F::object([("type", parts.at(which).clone())]);
        if given(args, "leading").is_some() || args.at(flag_key) == &F::Bool(false) {
            self.remove.push(below);
        } else if flag(v, "drawer") && parts.has("drawer") {
            self.insert.push(("leading", button("drawer")));
        } else if !route.has("canPop") {
            if given(args, below).is_some() {
                self.implied = true;
            } else if route.is_object() || flag(args, flag_key) {
                self.issue = Some("a way back when a page lies below it");
            }
        } else if !flag(route, "canPop") {
            self.remove.push(below);
        } else if bar.has("cancel") {
            if flag(route, "isDialog") && flag(route, "isPage") {
                self.remove.push(below);
                self.cancel = true;
            } else if flag(v, "sheet") {
                self.remove.push(below);
            } else {
                self.implied = true;
                if given(args, below).is_some() {
                    return;
                }
                if flag(route, "isTitled") && !route.has("previousTitle") {
                    self.issue = Some("the title of the page below it");
                }
                if flag(route, "isTitled")
                    && let Some(title) = given(route, "previousTitle")
                {
                    self.insert.push((below, title.clone()));
                } else {
                    self.insert.push(("leading", button("back")));
                }
            }
        } else {
            self.insert.push((
                "leading",
                button(if flag(route, "isDialog") {
                    "close"
                } else {
                    "back"
                }),
            ));
        }
    }

    fn remaining(&mut self, v: &'a F) {
        let bar = v.at("bar");
        let args = v.at("args");
        let route = v.at("route");
        if let [name, mark] = bar.at("title").items()
            && let (Some(name), Some(mark)) = (name.text(), mark.text())
        {
            self.remove.push(mark);
            if given(args, name).is_none() && args.at(mark) != &F::Bool(false) {
                if flag(route, "isTitled")
                    && let Some(title) = given(route, "title")
                {
                    self.insert.push((name, title.clone()));
                } else if !route.is_object() && flag(v, "askedTitle") {
                    self.issue.get_or_insert("the title of its route");
                }
            }
        }
        if let Some(mark) = bar.string("actions")
            && !flag(v, "actions")
            && args.at(mark) != &F::Bool(false)
            && flag(v, "endDrawer")
        {
            let button = F::object([("type", bar.at("parts").at("endDrawer").clone())]);
            self.insert.push(("actions", F::List(vec![button])));
        }
        for key in ["leading", "actions", "rests"] {
            if let Some(field) = bar.string(key) {
                self.remove.push(field);
            }
        }
    }
}

pub(super) fn bar(v: &F) -> F {
    let rule = v.at("bar");
    let mut plan = Bar::default();
    plan.leading(v);
    plan.remaining(v);
    let mut numbers = F::object([]);
    if plan.implied {
        numbers.put("implied-back", F::numeric(1.));
    }
    if flag(v, "resting")
        && let Some(key) = rule.string("rests")
        && v.at("args").at(key) != &F::Bool(false)
    {
        numbers.put("resting", F::numeric(1.));
    }
    let mut args = v.at("args").clone();
    if plan.cancel {
        args.put("leading", F::object([("cancel", F::Bool(true))]));
    }
    for (name, value) in plan.insert {
        args.put(name, value);
    }
    for key in plan.remove.into_iter().chain(["unknown", "numbers"]) {
        args.assign(key, None);
    }
    let mut out = F::object([("numbers", numbers)]);
    if let Some(what) = plan.issue {
        let kind = v.string("type").unwrap_or_default();
        out.put(
            "unknown",
            text(&format!(
                "{kind} shows {what}, and the facts do not include that"
            )),
        );
    }
    let collapse = rule.at("collapses");
    if let (Some(from), Some(to)) = (collapse.string("from"), collapse.string("to"))
        && Some(word(v.at("orientation"))) == collapse.string("in")
    {
        let large = given(&args, from).cloned();
        args.assign(from, None);
        if given(&args, to).is_none()
            && let Some(title) = large
        {
            args.put(to, title);
        }
        out.put("type", collapse.at("type").clone());
    }
    out.put("arguments", args);
    out
}
