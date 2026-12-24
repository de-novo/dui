//! Conditional elements and children.

use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

#[test]
fn conditional_early_returns_become_state_branches() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { useQuery } from '@tanstack/react-query'
export default function App() {
  const org = useQuery({ queryKey: ['org'] })
  if (org.isError) return <p>Error</p>
  if (org.isPending) return <p>Loading</p>
  return <ul>{org.data.map((item) => <li key={item}>{item}</li>)}</ul>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    assert!(
        matches!(&app.root, m::Node::Branch(branch) if matches!(&branch.arms[1].children[0], m::Node::Branch(_))),
        "early returns must become nested branches: {:#?}",
        app.root
    );
}

#[test]
fn local_jsx_under_a_conditional_native_tag_keeps_the_children_outlet() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
export default function App({wide, children}: {wide: boolean; children: React.ReactNode}) {
  const Frame = wide ? "main" : "section";
  const content = <Frame>{children}</Frame>;
  return <article>{content}</article>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let component = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let root = serde_json::to_value(&component.root).expect("json");
    let arms = &root["children"][0]["arms"];
    for (index, tag) in ["main", "section"].into_iter().enumerate() {
        assert_eq!(arms[index]["children"][0]["tag"], tag);
        assert_eq!(arms[index]["children"][0]["children"][0]["kind"], "outlet");
    }
}

#[test]
fn mixed_native_and_component_conditional_tag_stays_a_branch() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
export default function Button({asChild = false, children}: {asChild?: boolean; children: React.ReactNode}) {
  const Comp = asChild ? Slot.Root : "button";
  return <Comp className="host">{children}</Comp>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let component = model
        .components
        .iter()
        .find(|c| c.name == "Button")
        .expect("Button");
    let root = serde_json::to_value(&component.root).expect("json");
    assert_eq!(
        root["kind"], "branch",
        "mixed host choice must not pick one arm statically: {root:#?}"
    );
    let arms = root["arms"].as_array().expect("arms");
    let otherwise = &arms[1]["children"][0];
    assert_eq!(otherwise["tag"], "button");
}

pub(super) fn component_named<'a>(model: &'a m::SourceModel, name: &str) -> &'a m::Component {
    model
        .components
        .iter()
        .find(|component| component.name == name)
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn walk_nodes(node: &m::Node, visit: &mut impl FnMut(&m::Node)) {
    visit(node);
    for child in node.children() {
        walk_nodes(child, visit);
    }
}

fn tags_under(node: &m::Node, tag: &str) -> Vec<String> {
    let mut ids = Vec::new();
    walk_nodes(node, &mut |current| {
        if let m::Node::Element(element) = current
            && element.tag == tag
        {
            ids.push(element.id.clone());
        }
    });
    ids
}

const SUBMIT_CONTROL: &str = r#"function SubmitControl({
  children,
  stacked = false,
}: {
  children?: React.ReactNode;
  stacked?: boolean;
}) {
  const mark = (
    <>
      {children}
      <small>!</small>
    </>
  );
  const echo = <>{mark}</>;
  return (
    <button type="submit">
      {stacked ? (
        <strong>
          {mark}
          {echo}
        </strong>
      ) : (
        mark
      )}
    </button>
  );
}
export default function NoticePage() {
  return (
    <section>
      <SubmitControl>Send notice</SubmitControl>
      <SubmitControl stacked>Send notice</SubmitControl>
    </section>
  );
}
"#;

#[test]
fn immutable_jsx_consts_keep_outlets_in_both_conditional_arms() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(dir.path().join("App.tsx"), SUBMIT_CONTROL).expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let control = component_named(&model, "SubmitControl");
    assert!(
        control
            .slots
            .iter()
            .all(|slot| slot.name != "mark" && slot.name != "echo"),
        "proven JSX consts stay out of the external slot list: {:?}",
        control.slots
    );
    let children_slot = control
        .slots
        .iter()
        .find(|slot| slot.name == "children")
        .expect("children prop");
    assert_eq!(children_slot.ty, m::TypeRef::Node);
    let m::Node::Element(button) = &control.root else {
        panic!("button root: {:?}", control.root);
    };
    assert_eq!(button.tag, "button");
    let m::Node::Branch(branch) = &button.children[0] else {
        panic!("conditional child: {:?}", button.children);
    };
    let true_small = tags_under(&branch.arms[0].children[0], "small");
    let false_small = tags_under(&branch.arms[1].children[0], "small");
    assert_eq!(
        true_small.len(),
        2,
        "mark and echo both render on the true arm"
    );
    assert_eq!(false_small.len(), 1, "the false arm renders mark");
    assert!(
        tags_under(&branch.arms[0].children[0], "strong").len() == 1
            && tags_under(&branch.arms[1].children[0], "strong").is_empty()
    );
    let mut outlets = Vec::new();
    let mut ids = Vec::new();
    let mut small_at = Vec::new();
    walk_nodes(&control.root, &mut |node| {
        ids.push(node.id().to_owned());
        if let m::Node::Outlet(outlet) = node {
            outlets.push(outlet.slot.clone());
        }
        if let m::Node::Element(element) = node
            && element.tag == "small"
        {
            small_at.push(element.location.start);
        }
    });
    assert_eq!(outlets.len(), 3);
    assert!(outlets.iter().all(|slot| slot == &children_slot.id));
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "each use has its own node id");
    assert!(small_at.iter().all(|start| *start < button.location.start));
    assert!(small_at.windows(2).all(|pair| pair[0] == pair[1]));
}

#[test]
fn unresolved_jsx_locals_are_not_treated_as_children() {
    let cases = [
        (
            "mutable",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  let mark = <>{children}<small>!</small></>;
  return <button>{mark}</button>;
}"#,
        ),
        (
            "before declaration",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  return <button>{mark}</button>;
  const mark = <>{children}<small>!</small></>;
}"#,
        ),
        (
            "shadowed",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  const mark = <>{children}<small>!</small></>;
  if (children) {
    let mark = <em>shadow</em>;
    return <button>{mark}</button>;
  }
  return <button>{mark}</button>;
}"#,
        ),
        (
            "later let",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  const mark = <>{children}<small>!</small></>;
  if (children) {
    return <button>{mark}</button>;
    let mark = <em>later</em>;
  }
  return <button>{mark}</button>;
}"#,
        ),
        (
            "destructured",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  const mark = <>{children}<small>!</small></>;
  if (children) {
    const { mark } = { mark: <em>inner</em> };
    return <button>{mark}</button>;
  }
  return <button>{mark}</button>;
}"#,
        ),
        (
            "cyclic",
            r#"export default function Page() {
  const mark = <>{echo}</>;
  const echo = <>{mark}<small>!</small></>;
  return <button>{mark}</button>;
}"#,
        ),
        (
            "assigned",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  const mark = <>{children}<small>!</small></>;
  mark = <em>changed</em>;
  return <button>{mark}</button>;
}"#,
        ),
        (
            "function value",
            r#"export default function Page() {
  const mark = () => <small>nope</small>;
  return <button>{mark}</button>;
}"#,
        ),
        (
            "uninvoked call",
            r#"export default function Page({ stacked = false }: { stacked?: boolean }) {
  const mark = () => <small>nope</small>;
  return <button>{stacked ? mark() : mark}</button>;
}"#,
        ),
        (
            "module const",
            r#"const mark = <small>nope</small>;
export default function Page() {
  return <button>{mark}</button>;
}"#,
        ),
    ];
    for (name, source) in cases {
        let dir = tempfile::tempdir().expect("temp project");
        fs::write(dir.path().join("App.tsx"), source).expect("entry");
        let model = extract(dir.path(), Path::new("App.tsx")).expect(name);
        m::validate(&model).expect(name);
        let page = component_named(&model, "Page");
        let root_tags = tags_under(&page.root, "small");
        if matches!(name, "shadowed" | "later let" | "destructured") {
            let m::Node::Branch(branch) = &page.root else {
                panic!("{name}: {:?}", page.root);
            };
            assert!(
                tags_under(&branch.arms[0].children[0], "small").is_empty(),
                "{name} inner let must hide the const"
            );
            assert!(
                tags_under(&branch.arms[0].children[0], "em").is_empty(),
                "{name} must not execute the shadowed initializer"
            );
            assert_eq!(tags_under(&branch.arms[1].children[0], "small").len(), 1);
        } else {
            assert!(
                root_tags.is_empty(),
                "{name} lowered a JSX const that is not proven: {:?}",
                page.root
            );
        }
        assert!(
            !matches!(page.root, m::Node::RenderFunction(_)),
            "{name} treated a function as a child"
        );
    }
}
