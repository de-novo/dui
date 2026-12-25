//! Finds the files from which a list of routes can be reached.

use super::expressions::{descendants, pair_key};
use crate::{
    symbols::Files,
    syntax::{File, children},
};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

/// The keys without which an object is no route and leads to none.
const ROUTE_KEYS: [&str; 3] = ["path", "index", "children"];

/// The files that hold a list of routes, and those that get at one through their imports. A call
/// in any other file passes no route on.
pub(super) fn files_with_routes(files: &Files) -> BTreeSet<&str> {
    let mut importers: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut pending = Vec::new();
    for (path, file) in files {
        for (module, _) in file.bindings.values() {
            importers.entry(module).or_default().push(path);
        }
        if holds_route_list(file) {
            pending.push(path.as_str());
        }
    }
    let mut found = BTreeSet::new();
    while let Some(path) = pending.pop() {
        if found.insert(path) {
            pending.extend(importers.get(path).into_iter().flatten());
        }
    }
    found
}

fn holds_route_list(file: &File) -> bool {
    if file.path.ends_with(".css") {
        return false;
    }
    *file.route_list_cache.lock().get_or_insert_with(|| {
        descendants(file.tree.root_node())
            .into_iter()
            .any(|node| node.kind() == "array" && lists_routes(file, node))
    })
}

fn lists_routes(file: &File, array: Ast<'_>) -> bool {
    children(array)
        .into_iter()
        .filter(|item| item.kind() == "object")
        .flat_map(children)
        .filter_map(|pair| pair_key(file, pair))
        .any(|key| ROUTE_KEYS.contains(&key.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_file;
    use std::sync::Arc;
    use tree_sitter::Parser;

    fn file(path: &str, src: &str, imports: &[&str]) -> (String, Arc<File>) {
        let mut file = parse_file(path, src.to_owned(), &mut Parser::new()).expect("source");
        for module in imports {
            let export = ((*module).to_owned(), "list".to_owned());
            file.bindings.insert((*module).to_owned(), export);
        }
        (path.to_owned(), Arc::new(file))
    }

    #[test]
    fn only_files_that_can_pass_a_route_on_are_searched() {
        let files = Files::from([
            file(
                "app.tsx",
                "createRouter(list)",
                &["router.ts", "unrelated.ts"],
            ),
            file("router.ts", "export const list = table;", &["table.ts"]),
            file("table.ts", "export const list = [{ 'path': '/' }];", &[]),
            file("nested.ts", "make([{ children: rest }])", &[]),
            file("unrelated.ts", "make([{ title: 'path' }, 'index'])", &[]),
            file("page.tsx", "render(list)", &["unrelated.ts"]),
        ]);
        let expected = ["app.tsx", "nested.ts", "router.ts", "table.ts"];
        assert_eq!(files_with_routes(&files), BTreeSet::from(expected));
        assert_eq!(files_with_routes(&files), BTreeSet::from(expected));
    }
}
