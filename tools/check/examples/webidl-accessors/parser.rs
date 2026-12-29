//! Only interface declarations, their attributes and mixin inclusion affect this catalog.
use super::{BTreeMap, Result, Serialize};
use serde::{Serializer, ser::SerializeMap};
use std::collections::BTreeSet;

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Facts {
    attributes: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    readonly_attributes: BTreeSet<String>,
}
impl Facts {
    fn add(&mut self, name: &str, readonly: bool) {
        let (target, other) = if readonly {
            (&mut self.readonly_attributes, &self.attributes)
        } else {
            (&mut self.attributes, &self.readonly_attributes)
        };
        if !other.contains(name) {
            target.insert(name.to_owned());
        }
    }
    fn extend(&mut self, other: &Facts) {
        for name in &other.attributes {
            self.add(name, false)
        }
        for name in &other.readonly_attributes {
            self.add(name, true)
        }
    }
}
#[derive(Debug)]
pub(super) struct Interfaces(Vec<(String, Facts)>);
impl Serialize for Interfaces {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, facts) in &self.0 {
            map.serialize_entry(name, facts)?;
        }
        map.end()
    }
}
#[derive(Default)]
struct Index {
    entries: BTreeMap<String, Facts>,
    mixins: BTreeSet<String>,
    includes: Vec<(String, String)>,
}

struct Scanner<'a> {
    rest: &'a str,
}
fn identifier(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}
fn part(c: char) -> bool {
    identifier(c) || c.is_ascii_digit() || c == '-'
}
impl<'a> Scanner<'a> {
    fn space(&mut self) -> Result {
        loop {
            self.rest = self.rest.trim_start();
            if let Some(line) = self.rest.strip_prefix("//") {
                self.rest = line.split_once('\n').map_or("", |(_, tail)| tail);
            } else if let Some(block) = self.rest.strip_prefix("/*") {
                self.rest = block
                    .split_once("*/")
                    .ok_or("unterminated block comment")?
                    .1;
            } else {
                return Ok(());
            }
        }
    }
    fn take(&mut self, s: &str) -> Result<bool> {
        self.space()?;
        if let Some(tail) = self.rest.strip_prefix(s)
            && !(s.starts_with(identifier) && tail.starts_with(part))
        {
            self.rest = tail;
            return Ok(true);
        }
        Ok(false)
    }
    fn expect(&mut self, s: &str) -> Result {
        if self.take(s)? {
            Ok(())
        } else {
            Err(format!("expected '{s}'").into())
        }
    }
    fn word(&mut self) -> Result<&'a str> {
        self.space()?;
        if !self.rest.starts_with(identifier) {
            return Err("expected a word".into());
        }
        let end = self.rest.find(|c| !part(c)).unwrap_or(self.rest.len());
        let (word, tail) = self.rest.split_at(end);
        self.rest = tail;
        Ok(word)
    }
    // Return only the names in a member. An operation's argument named
    // 'attribute' must not be classified as an attribute declaration.
    fn through(&mut self, terminator: char) -> Result<Vec<&'a str>> {
        let mut stack = Vec::new();
        let mut words = Vec::new();
        let mut operation = false;
        loop {
            self.space()?;
            let ch = self
                .rest
                .chars()
                .next()
                .ok_or("unterminated definition or member")?;
            if identifier(ch) {
                let word = self.word()?;
                if !operation {
                    words.push(word);
                }
                continue;
            }
            self.rest = &self.rest[ch.len_utf8()..];
            if ch == terminator && stack.is_empty() {
                return Ok(words);
            }
            match ch {
                '"' => {
                    self.rest = self
                        .rest
                        .split_once('"')
                        .ok_or("unterminated string in member")?
                        .1;
                }
                '(' => {
                    if !words.contains(&"attribute") {
                        operation = true;
                    }
                    stack.push(')');
                }
                '<' => stack.push('>'),
                '{' => stack.push('}'),
                '[' => stack.push(']'),
                '>' | ']' | ')' | '}' => {
                    if stack.pop() != Some(ch) {
                        return Err("member missing semicolon or unmatched delimiter".into());
                    }
                }
                _ => (),
            }
        }
    }
    fn extended(&mut self) -> Result {
        if self.take("[")? {
            self.through(']')?;
        }
        Ok(())
    }
    fn interface(&mut self, index: &mut Index) -> Result {
        let mixin = self.take("mixin")?;
        let name = self.word()?;
        if mixin {
            index.mixins.insert(name.into());
        }
        if self.take(":")? {
            self.word()?;
        }
        self.expect("{")?;
        let facts = index.entries.entry(name.into()).or_default();
        while !self.take("}")? {
            self.extended()?;
            let words = self.through(';')?;
            let Some(i) = words.iter().position(|w| *w == "attribute") else {
                continue;
            };
            let modifiers = &words[..i];
            if modifiers.contains(&"static") {
                continue;
            }
            if !modifiers
                .iter()
                .all(|s| matches!(*s, "readonly" | "inherit" | "stringifier"))
            {
                return Err(format!("unsupported attribute modifiers in {words:?}").into());
            }
            let name = words
                .last()
                .filter(|w| **w != "attribute")
                .ok_or("attribute without a name")?;
            facts.add(name, modifiers.contains(&"readonly"));
        }
        self.expect(";")
    }
    fn parse(&mut self, index: &mut Index) -> Result {
        loop {
            self.extended()?;
            self.space()?;
            if self.rest.is_empty() {
                return Ok(());
            }
            match self.word()? {
                "interface" => self.interface(index)?,
                "partial" | "callback" if self.take("interface")? => self.interface(index)?,
                "partial" | "callback" | "dictionary" | "enum" | "typedef" | "namespace" => {
                    self.through(';')?;
                }
                target => {
                    if !self.take("includes")? {
                        return Err(format!("unsupported definition starting '{target}'").into());
                    }
                    let mixin = self.word()?;
                    self.expect(";")?;
                    index.includes.push((target.into(), mixin.into()));
                }
            }
        }
    }
}
pub(super) fn index(files: BTreeMap<String, String>) -> Result<Interfaces> {
    let mut index = Index::default();
    for (file, text) in files {
        Scanner { rest: &text }
            .parse(&mut index)
            .map_err(|e| format!("{file}: {e}"))?;
    }
    for (_, name) in &index.includes {
        if !index.mixins.contains(name) {
            return Err(format!("includes target '{name}' is not a mixin").into());
        }
    }
    let mut entries: Vec<_> = index
        .entries
        .extract_if(.., |name, _| !index.mixins.contains(name))
        .collect();
    for (name, facts) in &mut entries {
        for (_, mixin) in index.includes.iter().filter(|(lhs, _)| lhs == name) {
            let mut stack = vec![mixin];
            let mut seen = BTreeSet::new();
            while let Some(current) = stack.pop() {
                if !seen.insert(current) {
                    continue;
                }
                if let Some(members) = index.entries.get(current) {
                    facts.extend(members)
                }
                stack.extend(
                    index
                        .includes
                        .iter()
                        .filter(|(lhs, _)| lhs == current)
                        .map(|(_, rhs)| rhs),
                );
            }
        }
    }
    entries.retain(|(_, f)| !f.attributes.is_empty() || !f.readonly_attributes.is_empty());
    entries.sort_by_cached_key(|(name, _)| name.to_ascii_lowercase());
    Ok(Interfaces(entries))
}
#[cfg(test)]
mod tests {
    use super::{BTreeMap, Result, index};
    use serde_json::json;
    fn parse(text: &str) -> Result<serde_json::Value> {
        Ok(serde_json::to_value(index(BTreeMap::from([(
            "test.idl".into(),
            text.into(),
        )]))?)?)
    }
    #[test]
    fn resolves_partial_interfaces_and_mixin_cycles() -> Result {
        let output = parse(
            r#"[Exposed=(Window,Worker)] interface B : Parent {
           readonly attribute DOMString original;
           static attribute long skipped;
           undefined operation(DOMString attribute);
        };
        partial interface B { [Foo="]"] attribute (long or DOMString) value; };
        interface mixin A { attribute long original; attribute boolean enabled; };
        interface mixin C { readonly attribute long size; };
        A includes C; C includes A; B includes A;
        callback interface Listener { attribute DOMString name; };"#,
        )?;
        assert_eq!(
            output,
            json!({"B":{"attributes":["enabled","value"],"readonlyAttributes":["original","size"]},"Listener":{"attributes":["name"]}})
        );
        Ok(())
    }
    #[test]
    fn errors_retain_the_input_context() {
        for input in [
            "/*",
            "interface X { attribute long n };",
            "[x",
            "interface X { weird attribute long n; };",
            "X includes Unknown;",
            "unknown X;",
        ] {
            assert!(parse(input).is_err(), "{input}");
        }
    }
}
