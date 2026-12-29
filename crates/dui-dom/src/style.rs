//! Inline styles, and the one computed value that the recorded screens read.
use super::selector::Selector;
use super::value::{Answer, Value};
use super::{Dom, Object, dom, host, missing};

/// `animationName` as `animation-name`. A custom property stays.
fn css_name(name: &str) -> String {
    if name == "cssFloat" {
        return "float".into();
    }
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    let vendor = ["webkit-", "moz-", "ms-"]
        .iter()
        .any(|start| out.starts_with(start));
    if vendor { format!("-{out}") } else { out }
}

/// Lengths of zero get their unit and integers their limit, as a browser writes them. Other
/// values stay as given.
fn written(name: &str, value: &str) -> String {
    const LENGTHS: [&str; 9] = [
        "top",
        "right",
        "bottom",
        "left",
        "width",
        "height",
        "min-width",
        "min-height",
        "margin",
    ];
    match (name, value) {
        (name, "0") if LENGTHS.contains(&name) => "0px".into(),
        // An integer has 32 bits.
        ("z-index", _) if value.parse::<f64>().is_ok_and(|n| n > f64::from(i32::MAX)) => {
            i32::MAX.to_string()
        }
        _ => value.to_owned(),
    }
}

impl Dom {
    fn declarations(&mut self, element: u32) -> Result<&mut Vec<(String, String)>, String> {
        let element = self.get_mut(element)?;
        if element.styles.is_empty() && element.attribute("style").is_some_and(|s| !s.is_empty()) {
            return missing("reading a style attribute that the page wrote as text");
        }
        Ok(&mut element.styles)
    }
    /// Sets or removes one declaration and writes the attribute.
    fn declare(&mut self, element: u32, name: &str, value: &str) -> Result<(), String> {
        let value = value.trim_ascii();
        if value.contains(['!', ';', '{', '}']) {
            return missing(&format!("style value {value}"));
        }
        let all = self.declarations(element)?;
        let at = all.iter().position(|(other, _)| other == name);
        match (at, value.is_empty()) {
            (None, true) => return Ok(()),
            (Some(at), true) => drop(all.remove(at)),
            (Some(at), false) => all[at].1 = written(name, value),
            (None, false) => all.push((name.to_owned(), written(name, value))),
        }
        let text: Vec<_> = all
            .iter()
            .map(|(name, value)| format!("{name}: {value};"))
            .collect();
        self.get_mut(element)?.set("style", text.join(" "));
        Ok(())
    }
    fn styled(&self, style: u32) -> Result<u32, String> {
        match self.objects.get(style as usize) {
            Some(Object::Style(element)) => Ok(*element),
            _ => Err("Illegal invocation: a style expected".into()),
        }
    }
}

/// `style.setProperty(name, value)`.
pub fn set_property(this: u32, arguments: &[Value]) -> Answer {
    let [Value::Text(name), value] = arguments else {
        return missing("setProperty with a priority");
    };
    let value = if *value == Value::Null {
        String::new()
    } else {
        value.text()?
    };
    dom(|dom| {
        let element = dom.styled(this)?;
        dom.declare(element, name, &value)?;
        Ok(Value::Undefined)
    })
}
/// `style.name = value`.
pub fn write(this: u32, name: &str, value: &Value) -> Result<(), String> {
    let value = if *value == Value::Null {
        String::new()
    } else {
        value.text()?
    };
    dom(|dom| {
        let element = dom.styled(this)?;
        dom.declare(element, &css_name(name), &value)
    })
}
/// `style.name`.
pub fn read(this: u32, name: &str) -> Answer {
    dom(|dom| {
        let element = dom.styled(this)?;
        let name = css_name(name);
        let all = dom.declarations(element)?;
        let own = all.iter().find(|(other, _)| *other == name);
        // A shorthand could give the value.
        let short = |other: &str| {
            name.strip_prefix(other)
                .is_some_and(|rest| rest.starts_with('-'))
        };
        if own.is_none()
            && all
                .iter()
                .any(|(other, _)| !other.starts_with("--") && short(other))
        {
            return missing(&format!("style.{name} beside its shorthand"));
        }
        Ok(Value::Text(
            own.map(|(_, value)| value.clone()).unwrap_or_default(),
        ))
    })
}

/// One rule that says something about `animation-name`.
pub struct Rule {
    selector: String,
    value: String,
    /// The rule applies only under a condition that has no rule here.
    condition: Option<String>,
}
/// The animation rules and the names of the keyframes of a compiled sheet.
pub type Animations = (Vec<Rule>, Vec<String>);
fn animations(css: &str) -> Animations {
    let mut text = String::new();
    let mut rest = css;
    while let Some((before, comment)) = rest.split_once("/*") {
        text.push_str(before);
        rest = comment.split_once("*/").map_or("", |(_, after)| after);
    }
    text.push_str(rest);
    let mut open: Vec<String> = Vec::new();
    let (mut rules, mut names) = (Vec::new(), Vec::new());
    let mut start = 0;
    let mut quote = None;
    let mut end = |open: &[String], text: &str| {
        let Some(selector) = open.last().filter(|text| !text.starts_with('@')) else {
            return;
        };
        let above = &open[..open.len() - 1];
        if above
            .iter()
            .any(|at| at.starts_with("@keyframes") || at.starts_with("@-webkit-key"))
        {
            return;
        }
        let plain = |at: &&String| !at.starts_with("@layer");
        if let Some((name, value)) = text.split_once(':')
            && ["animation", "animation-name"].contains(&name.trim_ascii())
        {
            rules.push(Rule {
                selector: selector.clone(),
                value: value.trim_ascii().to_owned(),
                condition: above.iter().find(plain).cloned(),
            });
        }
    };
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match (quote, bytes[at]) {
            (_, b'\\') => at += 1,
            (Some(open), c) if c == open => quote = None,
            (Some(_), _) => {}
            (None, c @ (b'"' | b'\'')) => quote = Some(c),
            (None, b'{') => {
                let prelude = text[start..at].trim_ascii().to_owned();
                if let Some(name) = prelude.strip_prefix("@keyframes ") {
                    names.push(name.trim_ascii().to_owned());
                }
                open.push(prelude);
                start = at + 1;
            }
            (None, b';') => {
                end(&open, &text[start..at]);
                start = at + 1;
            }
            (None, b'}') => {
                end(&open, &text[start..at]);
                open.pop();
                start = at + 1;
            }
            (None, _) => {}
        }
        at += 1;
    }
    (rules, names)
}

/// The computed `animation-name`: `none` when no rule sets it. Two rules for one element would
/// need the cascade, and a condition or a variable would need its value. Those are refused.
pub fn animation_name(this: u32) -> Answer {
    let wanted = dom(|dom| {
        let all = dom.linked_sheets();
        all.into_iter()
            .filter(|href| !dom.sheets.contains_key(href))
            .collect::<Vec<_>>()
    });
    for href in wanted {
        let css = host(|host| host.file(&href))?;
        let Some(css) = css else {
            return missing(&format!("style sheet {href}"));
        };
        dom(|dom| dom.sheets.insert(href, animations(&css)));
    }
    dom(|dom| {
        let Some(Object::Computed(element)) = dom.objects.get(this as usize) else {
            return Err("Illegal invocation: a computed style expected".into());
        };
        let element = *element;
        let inline = &dom.get(element)?.styles;
        if inline
            .iter()
            .any(|(name, _)| name == "animation" || name == "animation-name")
        {
            return missing("computed animation-name of an inline style");
        }
        let mut found = Vec::new();
        let mut names = Vec::new();
        let inline = dom.written_sheets();
        let inline: Vec<_> = inline.iter().map(|css| animations(css)).collect();
        for (rules, own) in dom.sheets.values().chain(&inline) {
            names.extend(own);
            for rule in rules {
                for selector in Selector::list(&rule.selector) {
                    if selector.matches(dom, element)? {
                        found.push((rule.value.clone(), rule.condition.clone()));
                        break;
                    }
                }
            }
        }
        match &found[..] {
            [] => Ok(Value::Text("none".into())),
            [(value, None)] => {
                let mut words = value.split([' ', ',']);
                match words.find(|word| names.iter().any(|name| *name == word)) {
                    Some(name) if !value.contains(',') || value.contains('(') => {
                        Ok(Value::Text(name.to_owned()))
                    }
                    _ => missing(&format!("computed animation-name of {value}")),
                }
            }
            _ => missing("computed animation-name from several or conditional rules"),
        }
    })
}

/// The two media features that the recorded screens ask for.
pub fn media(query: &str) -> Result<bool, String> {
    let inside = query
        .trim_ascii()
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'));
    match inside.and_then(|text| text.split_once(':')) {
        Some(("prefers-color-scheme", scheme)) => Ok(scheme.trim_ascii() == "light"),
        Some(("max-width", width)) => {
            let width = width
                .trim_ascii()
                .strip_suffix("px")
                .and_then(|text| text.parse().ok());
            width.map_or_else(
                || missing(query),
                |width: f64| Ok(dom(|dom| dom.width) <= width),
            )
        }
        _ => missing(&format!("media query {query}")),
    }
}
