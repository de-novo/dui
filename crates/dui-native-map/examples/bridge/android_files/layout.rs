//! The elements of a layout or drawable file with the facts that its attributes state. A
//! reference to a resource stays a fact without a value.
use super::{
    ANDROID, F, full_name, text,
    values::{Written, decimal, literal, number, theme},
};
use roxmltree::{Document, Node};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::LazyLock,
};

/// Kinds that read flag names, tags or feature strings as they are written.
const TEXT_KINDS: [&str; 9] = [
    "family",
    "viewGravity",
    "layoutGravity",
    "inputType",
    "anyFlag",
    "orientation",
    "fontSettings",
    "composeLocale",
    "edgeLines",
];
/// Kinds for which `@null` means that nothing is drawn.
const EMPTY_KINDS: [&str; 2] = ["androidDrawable", "divider"];
/// The attributes that give a view its text. Only a `TextView` has them.
const WORDS: [&str; 2] = ["text", "hint"];

/// The attributes that the tables know, by their plain names.
struct Fields {
    rules: BTreeMap<String, F>,
    /// The names whose text the caller keeps as well.
    kept: BTreeSet<String>,
}

static FIELDS: LazyLock<Result<Fields, String>> = LazyLock::new(|| {
    let table = |data| serde_json::from_str::<F>(data).map_err(|error| error.to_string());
    let native = table(include_str!("../../../../../rules/input/native.v1.json"))?;
    let android = table(include_str!(
        "../../../../../rules/input/native-inputs/android.v1.json"
    ))?;
    let own = |rule: &F| {
        let name = rule.string("input")?.strip_prefix("Android/R.attr.")?;
        Some((name.to_owned(), rule.clone()))
    };
    let mut rules: BTreeMap<_, _> = ["entries", "unconverted"]
        .iter()
        .flat_map(|list| native.at(list).items().iter().filter_map(own))
        .collect();
    // An ImageView reads its own content, although a bitmap resource has the same attribute.
    let mut kept = BTreeSet::from(["src".to_owned()]);
    let groups = android.at("platforms").items().iter();
    for group in groups.filter(|group| group.string("platform") == Some("Android")) {
        for list in ["aliases", "bundles", "unconverted"] {
            for item in group.at(list).items() {
                let rule = match item.string("as") {
                    Some(name) => rules
                        .get(name.trim_start_matches("R.attr."))
                        .cloned()
                        .ok_or_else(|| format!("No rule for {name}"))?,
                    None => F::Record(Vec::new()),
                };
                for path in item.at("inputs").items().iter().filter_map(F::text) {
                    let name = path.trim_start_matches("R.attr.").to_owned();
                    if item.string("as").is_none() {
                        kept.insert(name.clone());
                    }
                    rules.insert(name, rule.clone());
                }
            }
        }
    }
    Ok(Fields { rules, kept })
});

/// Lines and columns of the places in a text, asked for in their order.
struct Places<'a> {
    file: &'a str,
    text: &'a str,
    at: usize,
    line: usize,
    column: usize,
}

impl Places<'_> {
    fn source(&mut self, range: Range<usize>, end: usize) -> F {
        let mut before = self.text[self.at..range.start].chars().peekable();
        while let Some(c) = before.next() {
            if c == '\n' || (c == '\r' && before.peek() != Some(&'\n')) {
                self.line += 1;
                self.column = 1;
            } else if c != '\r' {
                self.column += 1;
            }
        }
        self.at = range.start;
        let count = |value: usize| number(value as f64);
        F::object([
            ("syntax", text("inline")),
            ("text", text(&self.text[range.start..end])),
            (
                "location",
                F::object([
                    ("file", text(self.file)),
                    ("line", count(self.line)),
                    ("column", count(self.column)),
                    ("start", count(range.start)),
                    ("end", count(end)),
                ]),
            ),
        ])
    }
}

/// A constant that one of the writes lists. The order of flags such as `italic|bold` is free.
fn named<'a>(raw: &str, writes: &'a [F]) -> Option<&'a str> {
    let sorted = |names: &str| {
        let mut flags: Vec<_> = names.split('|').map(str::to_owned).collect();
        flags.sort_unstable();
        flags
    };
    let flags = sorted(raw);
    let names = writes
        .iter()
        .flat_map(|write| write.at("values").pairs())
        .map(|(name, _)| name.as_str());
    let same = |name: &&str| *name == raw || (flags.len() > 1 && sorted(name) == flags);
    names.into_iter().find(same)
}

/// The value of one attribute, which the rule of its name may read as more than a literal.
fn value(tag: &str, key: &str, raw: &str, rule: &F) -> Written {
    let writes = match rule.field("writes") {
        Some(writes) => writes.items(),
        None => std::slice::from_ref(rule),
    };
    let has = |kinds: &[&str]| {
        let mut own = writes.iter().filter_map(|write| write.string("kind"));
        own.any(|kind| kinds.contains(&kind))
    };
    let inert = rule.at("noEffect").items().iter();
    let constant = named(raw, writes).or_else(|| inert.filter_map(F::text).find(|one| *one == raw));
    let share = raw.strip_suffix('%').and_then(decimal);
    let mut value = if let Some(name) = constant {
        Written::of(match raw {
            "true" | "false" => F::Bool(raw == "true"),
            _ => text(name),
        })
    } else if raw == "@null" && has(&EMPTY_KINDS) {
        Written::of(F::Null)
    } else if has(&TEXT_KINDS) && !raw.starts_with(['@', '?']) {
        Written::of(text(raw))
    } else if let (true, Some(share)) = (tag == "inset" && key.starts_with("inset"), share) {
        Written {
            value: Some(number(share)),
            unit: Some("percent"),
        }
    } else {
        literal(raw)
    };
    // The shadow of a text is in raw drawing coordinates, where a dimension is not valid.
    if matches!(rule.string("part"), Some("x" | "y" | "blur")) {
        let plain = value.unit.is_none() && value.value.as_ref().and_then(F::number).is_some();
        value.unit = Some("px");
        if !plain {
            value = Written::default();
        }
    }
    value
}

fn element(node: Node<'_, '_>, parent: F, fields: &Fields, places: &mut Places<'_>) -> F {
    let tag = full_name(node.tag_name().namespace(), node.tag_name().name());
    let range = node.range();
    let source = places.text;
    let name = |c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>');
    let end = source[range.start..].find(name).unwrap_or(0) + range.start;
    let opening = places.source(range, end);
    let (mut facts, mut attributes, mut literals) = (Vec::new(), Vec::new(), Vec::new());
    let mut words = None;
    for attribute in node.attributes() {
        let (key, raw) = (attribute.name(), attribute.value());
        let own = attribute.namespace() == Some(ANDROID);
        let rule = fields.rules.get(key).filter(|_| own);
        if own {
            // The framework's own check mark names a variant of the control. The drawable fact
            // stays apart, because the theme may not say what it is.
            let mark = (key == "checkMark" && raw.starts_with("?android:attr/"))
                .then(|| theme(raw))
                .flatten();
            literals.push((key.to_owned(), text(mark.unwrap_or_else(|| raw.to_owned()))));
        }
        if rule.is_none() || fields.kept.contains(key) {
            attributes.push((full_name(attribute.namespace(), key), text(raw)));
        }
        let gives_words = own && WORDS.contains(&key);
        if rule.is_none() && !gives_words {
            continue;
        }
        let range = attribute.range();
        let end = range.end;
        let origin = places.source(range, end);
        if gives_words {
            words = Some(origin.clone());
        }
        let Some(rule) = rule else { continue };
        let Written { value, unit } = value(&tag, key, raw, rule);
        // The class of the view decides defaults that differ, such as the mode of a tint.
        let known = [
            ("platform", Some(text("Android"))),
            ("path", Some(text(format!("R.attr.{key}")))),
            ("owner", Some(text(&tag))),
            ("value", value),
            ("unit", unit.map(text)),
            ("from", Some(origin)),
        ];
        let known = known.into_iter();
        facts.push(F::Record(
            known
                .filter_map(|(name, value)| Some((name.to_owned(), value?)))
                .collect(),
        ));
    }
    let mut fields = vec![
        ("tag".to_owned(), text(tag)),
        ("parent".to_owned(), parent),
        ("facts".to_owned(), F::List(facts)),
        ("attributes".to_owned(), F::Record(attributes)),
        ("literals".to_owned(), F::Record(literals)),
        ("opening".to_owned(), opening),
    ];
    fields.extend(words.map(|words| ("words".to_owned(), words)));
    F::Record(fields)
}

/// The elements in the order of the file, each with the place of its parent in this list.
pub fn read(file: &str, source: &str) -> Result<F, String> {
    let fields = FIELDS.as_ref().map_err(Clone::clone)?;
    let document = Document::parse(source).map_err(|error| format!("{file}: {error}"))?;
    let mut places = Places {
        file,
        text: source,
        at: 0,
        line: 1,
        column: 1,
    };
    let nodes = document.root().descendants().filter(Node::is_element);
    let mut index = BTreeMap::new();
    let mut found = Vec::new();
    for node in nodes {
        let parent = node
            .parent()
            .and_then(|parent| index.get(&parent.id().get()));
        let parent = parent.map_or(F::Null, |at: &usize| number(*at as f64));
        index.insert(node.id().get(), found.len());
        found.push(element(node, parent, fields, &mut places));
    }
    Ok(F::List(found))
}
