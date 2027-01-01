//! The texts of the scripts and stylesheets that a server served, kept to tell a changed program from one whose
//! imports are only written with other addresses, as a server does to make a browser load a
//! changed file again.

use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read as _, Write as _},
    ops::Range,
};
use tree_sitter::{Node, Parser};

/// The texts by their digest.
#[derive(Default)]
pub(crate) struct ServedTexts {
    kept: BTreeMap<String, PackedText>,
    /// Those of screens that loaded since the last time that some were forgotten.
    loaded: BTreeSet<String>,
}

#[derive(Clone)]
pub(crate) struct PackedText(Vec<u8>);

impl PackedText {
    pub(crate) fn new(text: &[u8]) -> Option<Self> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(text).ok()?;
        encoder.finish().ok().map(Self)
    }

    fn read(&self) -> Option<String> {
        let mut text = String::new();
        GzDecoder::new(&self.0[..]).read_to_string(&mut text).ok()?;
        Some(text)
    }
}

/// How many texts are tried for one that nobody kept.
const TRIES: usize = 64;

/// Two addresses that stand at the same place of a program.
pub(crate) type Readdressed = Vec<(String, String)>;

impl ServedTexts {
    pub(crate) fn knows(&self, digest: &str) -> bool {
        self.kept.contains_key(digest)
    }

    pub(crate) fn keep(&mut self, digest: String, text: PackedText) {
        self.kept.insert(digest, text);
    }

    /// Keeps what a screen loaded. A look at all screens that began before does not know it, so it
    /// stays when that one forgets the others.
    pub(crate) fn keep_loaded(&mut self, digest: String, text: PackedText) {
        self.loaded.insert(digest.clone());
        self.keep(digest, text);
    }

    pub(crate) fn text(&self, digest: &str) -> Option<String> {
        self.kept.get(digest)?.read()
    }

    /// Forgets the texts that no screen was made of.
    pub(crate) fn retain(&mut self, wanted: impl Fn(&str) -> bool) {
        let loaded = std::mem::take(&mut self.loaded);
        self.kept
            .retain(|digest, _| wanted(digest) || loaded.contains(digest));
    }

    /// The addresses that the program `after` imports instead of those of `before`; nothing when
    /// anything else differs as well.
    pub(crate) fn readdressed(&self, before: &str, after: &str) -> Option<Readdressed> {
        let before = Module::parse(self.text(before)?)?;
        let after = Module::parse(self.text(after)?)?;
        if before.others().ne(after.others()) {
            return None;
        }
        let pairs = before.imports().zip(after.imports());
        Some(
            pairs
                .filter(|(before, after)| before != after)
                .map(|(before, after)| (before.to_owned(), after.to_owned()))
                .collect(),
        )
    }
}

/// Where the script `text` has the addresses that it imports.
pub(crate) fn imported(text: &str) -> Option<Vec<Range<usize>>> {
    Some(Module::parse(text.to_owned())?.imports)
}

/// The text `now` as it was with other addresses in the places `addresses`, each with those that
/// can have been there. `is_it` knows the text that is looked for.
pub(crate) fn as_before(
    now: &str,
    mut addresses: Vec<(Range<usize>, Vec<String>)>,
    is_it: impl Fn(&str) -> bool,
) -> Option<String> {
    addresses.sort_by_key(|(address, _)| address.start);
    let mut texts = vec![String::new()];
    let mut end = 0;
    for (address, mut choices) in addresses {
        choices.insert(0, now[address.clone()].to_owned());
        if texts.len() * choices.len() > TRIES {
            return None;
        }
        let between = &now[end..address.start];
        texts = texts
            .iter()
            .flat_map(|text| {
                let choices = choices.iter();
                choices.map(move |choice| [text, between, choice].concat())
            })
            .collect();
        end = address.end;
    }
    let mut texts = texts.into_iter().map(|text| text + &now[end..]);
    texts.find(|text| is_it(text))
}

/// A script, cut at the addresses it imports.
struct Module {
    text: String,
    imports: Vec<Range<usize>>,
    /// The reference to a source map (ECMA-426), which is not part of the program.
    source_map: Vec<Range<usize>>,
}

impl Module {
    fn parse(text: String) -> Option<Self> {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_javascript::LANGUAGE.into())
            .ok()?;
        let tree = parser.parse(&text, None)?;
        let mut module = Self {
            text,
            imports: Vec::new(),
            source_map: Vec::new(),
        };
        let mut waiting = vec![tree.root_node()];
        while let Some(node) = waiting.pop() {
            module.note(node);
            let mut cursor = node.walk();
            let children: Vec<_> = node.named_children(&mut cursor).collect();
            waiting.extend(children.into_iter().rev());
        }
        Some(module)
    }

    fn note(&mut self, node: Node<'_>) {
        let address = match node.kind() {
            "import_statement" | "export_statement" => node.child_by_field_name("source"),
            "call_expression" => node
                .child_by_field_name("function")
                .filter(|function| function.kind() == "import")
                .and_then(|_| node.child_by_field_name("arguments")?.named_child(0)),
            "comment" => {
                let text = &self.text[node.byte_range()];
                if text.starts_with("//# sourceMappingURL=") {
                    self.source_map.push(node.byte_range());
                }
                None
            }
            _ => None,
        };
        if let Some(address) = address.filter(|address| address.kind() == "string") {
            let range = address.byte_range();
            // The quotes stay.
            self.imports.push(range.start + 1..range.end - 1);
        }
    }

    fn imports(&self) -> impl Iterator<Item = &str> {
        self.imports.iter().map(|range| &self.text[range.clone()])
    }

    /// Everything but the imported addresses.
    fn others(&self) -> impl Iterator<Item = &str> {
        let mut cuts: Vec<_> = self.imports.iter().chain(&self.source_map).collect();
        cuts.sort_by_key(|range| range.start);
        let ends = cuts
            .iter()
            .map(|range| range.start)
            .chain([self.text.len()]);
        let starts = [0].into_iter().chain(cuts.iter().map(|range| range.end));
        let parts: Vec<_> = starts.zip(ends).map(|(from, to)| from..to).collect();
        parts.into_iter().map(|range| &self.text[range])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn readdressed(before: &str, after: &str) -> Option<Readdressed> {
        let mut texts = ServedTexts::default();
        for (digest, text) in [("before", before), ("after", after)] {
            let packed = PackedText::new(text.as_bytes()).expect("packed");
            texts.keep(digest.to_owned(), packed);
        }
        texts.readdressed("before", "after")
    }

    fn pairs(pairs: &[(&str, &str)]) -> Option<Readdressed> {
        let owned = pairs.iter();
        Some(
            owned
                .map(|(before, after)| ((*before).to_owned(), (*after).to_owned()))
                .collect(),
        )
    }

    #[test]
    fn a_program_whose_imports_have_other_addresses_is_the_same() {
        let before = "import \"/a.css\";\nimport {x} from '/b.js';\nexport * from \"/c.js\";\nconst d = () => import(\"/d.js\");\n//# sourceMappingURL=data:1";
        let after = "import \"/a.css?t=1\";\nimport {x} from '/b.js?t=1';\nexport * from \"/c.js\";\nconst d = () => import(\"/d.js?t=2\");\n//# sourceMappingURL=data:2";
        assert_eq!(
            readdressed(before, after),
            pairs(&[
                ("/a.css", "/a.css?t=1"),
                ("/b.js", "/b.js?t=1"),
                ("/d.js", "/d.js?t=2"),
            ])
        );
    }

    #[test]
    fn any_other_difference_is_another_program() {
        let before = "import \"/a.js\"; f(\"/a.js\")";
        for after in [
            "import \"/a.js\"; f(\"/a.js?t=1\")",
            "import \"/a.js\"; g(\"/a.js\")",
            "import \"/a.js\"; import \"/b.js\"; f(\"/a.js\")",
            "import \"/a.js\"; f(import(\"/a.js\"))",
            "import(\"/a.js\"); f(\"/a.js\")",
        ] {
            assert_eq!(readdressed(before, after), None, "{after}");
        }
    }

    #[test]
    fn an_unknown_text_proves_nothing() {
        assert_eq!(ServedTexts::default().readdressed("a", "b"), None);
    }
}
