//! A control can name colors directly, through a text style, or through
//! another control. Restrict only the initial control to its chosen variant.
use super::{F, present, text};
use std::collections::BTreeSet;

pub struct Looks(pub F);
struct Layers<'a>(Vec<&'a F>);

impl Looks {
    fn layers(&self, look: &str) -> Layers<'_> {
        let mut layers = vec![];
        let mut next = self.0.field(look);
        while let Some(table) = next {
            if layers.len() >= self.0.pairs().len() {
                break;
            }
            layers.push(table);
            next = table.string("extends").and_then(|k| self.0.field(k))
        }
        Layers(layers)
    }

    pub fn color(&self, look: &str, token: &str, scheme: &str) -> Option<&str> {
        let layers = self.layers(look);
        let mut key = token;
        let mut seen = BTreeSet::new();
        while seen.insert(key) {
            let entry = layers.find("colors", key)?;
            let value = entry
                .string(if scheme == "dark" { "dark" } else { "light" })
                .or_else(|| entry.string("light"))?;
            let Some(next) = value.strip_prefix('$') else {
                return Some(value);
            };
            key = next;
        }
        None
    }

    pub fn used(&self, look: &str, kind: &str, variant: Option<&F>) -> Vec<String> {
        let layers = self.layers(look);
        let mut reader = Reader {
            layers: &layers,
            seen: BTreeSet::new(),
            colors: vec![],
        };
        reader.read("controls", kind, variant);
        if !reader.seen.is_empty() {
            for layer in &layers.0 {
                if let Some(base) = layer.field("base") {
                    reader.follow(base, None)
                }
            }
        }
        reader.colors
    }

    pub fn apply(&self, control: &F, around: &F) -> F {
        let look = control.string("look").unwrap_or_default();
        let beside = around.at("beside");
        let theme = if beside.string("look") == Some(look) {
            beside
        } else {
            around
        };
        if !present(theme) {
            return control.clone();
        }
        let used = self.used(
            look,
            control.string("kind").unwrap_or_default(),
            Some(control.at("variant")),
        );
        let mut colors = theme
            .at("colors")
            .pairs()
            .iter()
            .filter(|(k, _)| used.contains(k))
            .cloned()
            .collect::<Vec<_>>();
        colors.sort_by(|a, b| a.0.cmp(&b.0));
        let mut out = control.clone();
        if !present(control.at("scheme"))
            && let Some(s) = theme.string("scheme")
        {
            out.put("scheme", text(s))
        }
        if !colors.is_empty() {
            out.put("colors", F::Record(colors))
        }
        out
    }
}

impl<'a> Layers<'a> {
    fn find(&self, field: &str, key: &str) -> Option<&'a F> {
        self.0.iter().find_map(|layer| layer.at(field).field(key))
    }
}

struct Reader<'a> {
    layers: &'a Layers<'a>,
    seen: BTreeSet<(String, String)>,
    colors: Vec<String>,
}

fn suits(entry: &F, variant: &F) -> bool {
    ["if", "only"]
        .into_iter()
        .flat_map(|k| entry.at(k).items())
        .filter_map(F::text)
        .all(|test| {
            let negative = test.starts_with('!');
            let Some(names) = test.trim_start_matches('!').strip_prefix("variant:") else {
                return true;
            };
            names.split('|').any(|name| Some(name) == variant.text()) != negative
        })
}

fn walk(value: &F, variant: Option<&F>, visit: &mut impl FnMut(&F)) {
    visit(value);
    for item in value
        .items()
        .iter()
        .filter(|v| variant.is_none_or(|w| suits(v, w)))
    {
        walk(item, variant, visit)
    }
    for (_, v) in value.pairs() {
        walk(v, variant, visit)
    }
}

impl Reader<'_> {
    fn read(&mut self, field: &str, key: &str, variant: Option<&F>) {
        let Some(entry) = self.layers.find(field, key) else {
            return;
        };
        if !self.seen.insert((field.into(), key.into())) {
            return;
        }
        if field == "colors" {
            self.colors.push(key.into())
        }
        self.follow(entry, variant)
    }

    fn tokens(&mut self, value: &str) {
        for tail in value.split('$').skip(1) {
            if !tail.starts_with(|c: char| c.is_ascii_lowercase()) {
                continue;
            }
            let token = tail
                .split(|c: char| !c.is_ascii_alphanumeric())
                .next()
                .unwrap_or_default();
            self.read("colors", token, None)
        }
    }

    fn follow(&mut self, entry: &F, variant: Option<&F>) {
        walk(entry, variant, &mut |v| {
            if let Some(s) = v.text() {
                self.tokens(s)
            }
            for (k, _) in v.pairs() {
                self.tokens(k)
            }
        });
        walk(entry, variant, &mut |v| {
            if let Some(name) = v.string("type") {
                self.read("text", name, None)
            }
            if let Some(kind) = v.at("use").string("kind") {
                self.read("controls", kind, None)
            }
        });
    }
}
