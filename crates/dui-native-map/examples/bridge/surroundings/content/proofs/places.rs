//! Enumerate visible control inputs in the same order as the installed look
//! description. Repeated items have their own state and numbering context.
use super::*;
#[derive(Default)]
struct Places {
    seen: std::collections::BTreeSet<String>,
    ordered: Vec<String>,
}
impl Places {
    fn add(&mut self, s: impl Into<String>) {
        let s = s.into();
        if self.seen.insert(s.clone()) {
            self.ordered.push(s)
        }
    }
    fn numbers(&mut self, name: &str) {
        for n in name.split('/') {
            match n {
                "rest" | "whole" | "level" => self.add("number value"),
                "span" => self.add("number start"),
                "secondaryShare" => self.add("number secondary"),
                "each" | "hue" | "saturation" | "brightness" => {}
                "units" => {
                    self.add("number minimum");
                    self.add("number maximum")
                }
                _ => self.add(format!("number {n}")),
            }
        }
    }
    fn place(&mut self, field: &str, value: &str) {
        if field == "slot" {
            if let Some(slot) = value.strip_prefix("each:") {
                self.add(format!("slot {slot}-1"));
                return;
            }
            if value == "each" {
                return;
            }
        }
        self.add(format!("{field} {value}"))
    }
    fn one(&mut self, condition: &str, repeated: bool, items: bool) {
        let plain = condition.strip_prefix('!').unwrap_or(condition);
        let Some((field, names)) = plain.split_once(':') else {
            if items {
                return;
            }
            match plain {
                "first" | "last" if !repeated => {
                    self.add("number index");
                    self.add("number count")
                }
                "first" | "last" | "odd" => {}
                "current" => self.add("number index"),
                "filled" => self.add("number value"),
                _ => self.add(format!("state {plain}")),
            }
            return;
        };
        if matches!(field, "item" | "next") {
            if items {
                self.one(names, true, false)
            }
            return;
        }
        if items {
            return;
        }
        let first = names.split('=').next().unwrap_or_default();
        match field {
            "below" | "at" | "current" | "before" | "after" => self.place("number", names),
            "has" => {
                for n in names.split('|') {
                    self.place("number", n)
                }
            }
            "more" => self.add(format!("slot {first}")),
            "is" => self.place("number", first),
            "odd" => self.add(format!("slot {names}")),
            "above" => {
                self.add("number value");
                if as_number(text(names)).is_nan() {
                    self.place("number", names)
                }
            }
            "less" => {
                for n in names.split('=') {
                    self.place("number", n)
                }
            }
            "reaches" => self.numbers(first),
            "column" => self.place("number", names.split('/').next().unwrap_or_default()),
            _ => {
                for n in names.split('|') {
                    self.place(field, n)
                }
            }
        }
    }
    fn conditions(&mut self, values: Js, repeated: bool, items: bool) {
        for condition in entries(values) {
            for part in string_value(condition).split(" or ") {
                self.one(part, repeated, items)
            }
        }
    }
    fn lengths(&mut self, v: Js) {
        if !is_object(v) {
            return;
        }
        let times = v.field("times");
        if is_string(times) {
            let s = string_value(times);
            if !s.starts_with("item:") {
                self.numbers(&s)
            }
        }
        for k in entries(keys(v)) {
            self.lengths(get(v, k))
        }
    }
    fn part(&mut self, part: Js, outer: bool, items: bool) {
        let repeat = part.field("repeat");
        let repeated = outer || repeat != NONE;
        self.conditions(fallback(part.field("only"), array), repeated, items);
        let when = fallback(part.field("when"), array);
        for row in entries(when) {
            self.conditions(flat_one(list(&[row.field("if")])), repeated, items)
        }
        if !items {
            if part.yes("slot") {
                self.place("slot", &string_value(part.field("slot")))
            }
            if is_string(repeat) {
                let s = string_value(repeat);
                let mut fields = s.split(':');
                let kind = fields.next().unwrap_or_default();
                let name = fields.next().unwrap_or("undefined");
                match kind {
                    "each" => {
                        self.add(format!("number {name}-1"));
                        self.add(format!("slot {name}-1"))
                    }
                    "slot" => self.add(format!("slot {name}")),
                    _ => self.numbers(&s),
                }
            }
            let used = part.field("use");
            let slots = fallback(used.field("slots"), fresh);
            for key in entries(keys(slots)) {
                self.add(format!("slot {}", string_value(get(slots, key))))
            }
            for v in entries(fallback(used.field("inherit"), array)) {
                self.place("state", &string_value(v))
            }
            for v in entries(fallback(used.field("shared"), array)) {
                self.place("number", &string_value(v))
            }
            for value in [
                part.field("style"),
                part.field("arc"),
                part.field("morph"),
                used.field("numbers"),
            ] {
                self.lengths(value)
            }
            for v in entries(when) {
                self.lengths(v.field("style"))
            }
        }
        for v in entries(fallback(part.field("parts"), array)) {
            self.part(v, repeated, items)
        }
    }
}
pub(super) fn observed(control: Js, items: bool) -> Js {
    let mut out = Places::default();
    out.part(control.field("root"), false, items);
    if !items {
        for name in entries(fallback(control.field("plain"), array)) {
            let n = string_value(name);
            out.place("variant", &n);
            out.place("size", &n)
        }
        for name in entries(fallback(control.field("hands"), array)) {
            let s = string_value(name);
            let mut pair = s.split(" if ").next().unwrap_or_default().split(':');
            match pair.next().unwrap_or_default() {
                "first" | "last" | "variant" | "size" => {}
                "number" => out.place("number", pair.next().unwrap_or("undefined")),
                field => out.place("state", field),
            }
        }
        if out.seen.contains("number value") {
            out.add("number minimum");
            out.add("number maximum")
        }
        for entry in entries(fallback(control.field("open"), array)) {
            out.conditions(fallback(entry.field("if"), array), true, false)
        }
    }
    let result = array();
    for v in out.ordered {
        append(result, text(&v))
    }
    result
}
