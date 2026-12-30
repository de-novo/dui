//! What a source file looks like without its display text and its style values. A save that
//! leaves this the same cannot change the routes, so the router need not run again.
//!
//! The router runs the code of the app, so any value can decide on a route. Only what no route
//! can read is left out: words between JSX tags, strings in a `className` and the rules of a
//! style sheet. Anything unknown stays in.

use super::candidates::names_a_router;
use dui_core::source_model as sm;
use std::{
    collections::BTreeMap,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    ops::Range,
    path::Path,
};

/// The shape of each source file, as a hash.
pub(crate) type Shapes = BTreeMap<String, u64>;

/// The shapes of the sources. A file without one can always change the routes.
pub(crate) fn shapes(source_root: &Path, model: &sm::SourceModel) -> Shapes {
    let files = model.files.iter().map(|file| file.path.as_str());
    let shapes = files.filter_map(|file| Some((file.to_owned(), shape(source_root, file)?)));
    shapes.collect()
}

pub(crate) fn shape(source_root: &Path, file: &str) -> Option<u64> {
    if file.contains(".config.") {
        return None;
    }
    let read = || fs::read_to_string(source_root.join(file)).ok();
    let mut hasher = DefaultHasher::new();
    match Path::new(file).extension()?.to_str()? {
        // Code can read the names of a CSS module.
        "css" if !file.ends_with(".module.css") => {
            for rule in rules_that_name_a_file(&read()?) {
                rule.hash(&mut hasher);
            }
        }
        extension @ ("ts" | "tsx" | "js" | "jsx") => {
            let source = read()?;
            if names_a_router(&source) {
                return None;
            }
            let (mut rest, mut from) = (String::new(), 0);
            for shown in shown_only(&source, extension != "ts")? {
                rest += &source[from..shown.start];
                from = shown.end;
            }
            rest += &source[from..];
            rest.hash(&mut hasher);
        }
        _ => return None,
    }
    Some(hasher.finish())
}

/// `@import "other.css"` and rules like it, such as `@plugin`: the build reads that file too.
fn rules_that_name_a_file(css: &str) -> impl Iterator<Item = &str> {
    css.split([';', '{', '}'])
        .filter(|rule| rule.contains('@') && (rule.contains(['"', '\'']) || rule.contains("url(")))
}

/// The parts of a source that are only shown, in their order. None for a source with an error.
fn shown_only(source: &str, has_jsx: bool) -> Option<Vec<Range<usize>>> {
    let language = if has_jsx {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&language.into()).ok()?;
    let tree = parser.parse(source, None)?;
    if tree.root_node().has_error() {
        return None;
    }
    let mut found = Vec::new();
    let mut pending = vec![(tree.root_node(), false)];
    while let Some((node, in_class)) = pending.pop() {
        let is_shown = match node.kind() {
            "jsx_text" | "html_character_reference" => true,
            "string_fragment" | "escape_sequence" => in_class,
            _ => false,
        };
        if is_shown {
            found.push(node.byte_range());
            continue;
        }
        let is_class = node.kind() == "jsx_attribute"
            && (node.child(0)).is_some_and(|name| &source[name.byte_range()] == "className");
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();
        if node.kind() == "jsx_element" {
            // The spaces beside a text are no part of its node.
            let pairs = children.windows(2);
            found.extend(pairs.map(|pair| pair[0].end_byte()..pair[1].start_byte()));
        }
        pending.extend((children.into_iter()).map(|child| (child, in_class || is_class)));
    }
    found.sort_by_key(|part| part.start);
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"import { cn } from "./cn";
export const PATHS = ["/orders"];
export function Orders({ open }) {
  if (!open) return <Navigate to="/login" />;
  return <p className={cn("p-2", open && `m-${1} flex`)} title="All">Your &amp; my orders{"!"}</p>;
}
"#;

    fn of(file: &str, source: &str) -> Option<u64> {
        let folder = tempfile::tempdir().expect("folder");
        fs::write(folder.path().join(file), source).expect("written");
        shape(folder.path(), file)
    }

    /// Whether the change of `from` to `to` leaves the shape of the page the same.
    fn keeps(from: &str, to: &str) -> bool {
        assert_eq!(PAGE.matches(from).count(), 1, "{from}");
        let before = of("orders.tsx", PAGE);
        assert!(before.is_some());
        before == of("orders.tsx", &PAGE.replace(from, to))
    }

    #[test]
    fn only_words_between_tags_and_class_names_leave_the_shape_the_same() {
        for (from, to) in [
            ("Your &amp; my orders", "All\n    of them"),
            ("Your &amp; my orders", ""),
            ("\"p-2\"", "\"p-4 md:p-8\""),
            (" flex", " grid"),
        ] {
            assert!(keeps(from, to), "{from} to {to}");
        }
        for (from, to) in [
            ("/orders", "/bills"),
            ("/login", "/start"),
            ("\"All\"", "\"None\""),
            ("\"!\"", "\"?\""),
            ("./cn", "./class"),
            ("!open", "open"),
            ("Orders(", "Bills("),
            ("open &&", "!open &&"),
            ("m-${1}", "m-${2}"),
            ("Your", "<b>Your</b>"),
        ] {
            assert!(!keeps(from, to), "{from} to {to}");
        }
    }

    #[test]
    fn a_style_sheet_has_the_shape_of_the_files_that_it_names() {
        let css = "@import \"base.css\";\n@media (width > 9px) { a { color: red } }";
        let before = of("app.css", css);
        assert!(before.is_some());
        assert_eq!(before, of("app.css", &css.replace("red", "blue")));
        assert_eq!(before, of("app.css", &css.replace("9px", "8px")));
        assert_ne!(before, of("app.css", &css.replace("base", "other")));
        let more = format!("/* new */ @import url(more.css);\n{css}");
        assert_ne!(before, of("app.css", &more));
    }

    #[test]
    fn what_can_always_change_the_routes_has_no_shape() {
        let router = "import { createBrowserRouter } from 'react-router';";
        for (file, source) in [
            ("router.tsx", router),
            ("vite.config.ts", "export default {};"),
            ("page.module.css", "a { color: red }"),
            ("package.json", "{}"),
            ("broken.tsx", "export const a = <p>;"),
        ] {
            assert_eq!(of(file, source), None, "{file}");
        }
        assert_eq!(shape(Path::new("nowhere"), "gone.tsx"), None);
    }
}
