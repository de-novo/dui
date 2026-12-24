//! Installed fonts the system keeps out of its lists. Apple names them with a leading dot,
//! such as `.SF Compact`, the font of the Touch Bar, and Core Text gives GPUI no face for such
//! a family. Its file is read like the `local()` source of a page's `@font-face` rule.

use super::{
    registry::{self, Page},
    system_font,
};
use serde_json::json;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

thread_local! {
    /// The families asked for so far. They stay loaded: any text may name them.
    static HIDDEN: RefCell<BTreeMap<String, Option<Rc<Page>>>> = const { RefCell::new(BTreeMap::new()) };
}

/// The hidden family `name` as a page of its own with one family, if its file is installed.
pub(super) fn page(name: &str) -> Option<Rc<Page>> {
    if !name.starts_with('.') {
        return None;
    }
    if let Some(known) = HIDDEN.with(|hidden| hidden.borrow().get(name).cloned()) {
        return known;
    }
    let faces = if name == system_font::NAME {
        system_font::faces()
    } else {
        vec![json!({
            "family": name,
            "screenEvidence": {"status": "applies"},
            "sources": [{"kind": "local", "name": name}],
        })]
    };
    let model = json!({"documentStyle": {"fontFaces": faces}});
    let page = registry::page(&model, &mut |_| None)
        .filter(|page| page.families.iter().any(|family| !family.failed()));
    HIDDEN.with(|hidden| hidden.borrow_mut().insert(name.to_owned(), page.clone()));
    page
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn a_family_named_with_a_dot_is_read_from_its_file() {
        let page = page(".SF Compact").expect("the font of the Touch Bar");
        let file = page.families[0].faces[0].file.as_ref().expect("its file");
        assert!(file.has('a') && file.axis(b"wght").is_some());
        assert!(super::page(".No Such Font").is_none());
        assert!(super::page("Menlo").is_none());
    }
}
