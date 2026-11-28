//! Module boundaries preserve authored content without inferring the package implementation.
use dui_core::source_model::Node;
use dui_lang_typescript::extract;
use std::{fs, path::Path};

#[test]
fn follows_immutable_external_aliases_but_leaves_dynamic_wrappers_unknown() {
    let dir = tempfile::tempdir().expect("temporary fixture");
    let root = dir.path();
    fs::write(
        root.join("wrappers.tsx"),
        r#"
import * as Menu from 'sample-menu';
import {Panel as Surface} from 'sample-panel';
const First = Menu.Provider;
export const Callout = First;
export const Tray = Surface;
export let Mutable = Menu.Root;
export const Chosen = choose(Menu.Root);
export function Plain({children}) { return <section>{children}</section> }
"#,
    )
    .expect("write aliases");
    fs::write(
        root.join("index.ts"),
        "export {Callout as Boundary, Tray, Plain, Mutable, Chosen} from './wrappers'",
    )
    .expect("write barrel");
    fs::write(
        root.join("App.tsx"),
        r#"
import {Boundary, Tray, Plain, Mutable, Chosen} from './index';
import {createContext} from 'react';
const Mode = createContext(null);
export default function App() { return <main>
  <Boundary><h1>Authored heading</h1></Boundary>
  <Tray><p>Caption</p></Tray><Plain><p>Local child</p></Plain>
  <Mutable><p>Mutable</p></Mutable><Chosen><p>Dynamic</p></Chosen>
  <Mode.Provider value="local"><p>Context-backed</p></Mode.Provider>
</main> }"#,
    )
    .expect("write entry");
    let model = extract(root, Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("entry");
    let Node::Element(root) = &app.root else {
        panic!("missing main")
    };
    for (node, (package, tag, child_tag)) in root.children.iter().take(2).zip([
        ("sample-menu", "Provider", "h1"),
        ("sample-panel", "Panel", "p"),
    ]) {
        let Node::Element(external) = node else {
            panic!("missing external boundary: {node:?}")
        };
        assert_eq!(external.module.as_deref(), Some(package));
        assert_eq!(external.tag, tag);
        assert!(
            matches!(external.children.first(), Some(Node::Element(el)) if el.tag == child_tag)
        );
    }
    assert!(matches!(&root.children[2], Node::Instance(_)));
    assert!(matches!(&root.children[3], Node::Placeholder(_)));
    assert!(matches!(&root.children[4], Node::Placeholder(_)));
    assert!(matches!(&root.children[5], Node::Fragment(group) if group.provides.is_some()));
}
