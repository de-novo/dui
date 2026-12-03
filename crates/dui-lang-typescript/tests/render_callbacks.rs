use dui_core::source_model::{self as m, Expr, Node};
use std::path::Path;

#[test]
fn record_and_named_callbacks_bind_positional_arguments_and_capture_props() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/render-callbacks");
    let model = dui_lang_typescript::extract(&fixture, Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid callback scope");
    let collection = model
        .components
        .iter()
        .find(|c| c.name == "Collection")
        .expect("Collection");
    let Node::Instance(rows) = &collection.root else {
        panic!("Rows instance")
    };
    let Expr::Array { items } = &rows.props["fields"] else {
        panic!("field array")
    };
    let Expr::Object { properties } = &items[0] else {
        panic!("field record")
    };
    for value in [&properties["paint"], &rows.props["compact"]] {
        let Expr::Template { node } = value else {
            panic!("callback expression")
        };
        let Node::RenderFunction(function) = node.as_ref() else {
            panic!("render callback")
        };
        let Node::Element(tag) = &function.children[0] else {
            panic!("callback markup")
        };
        let parts: Vec<_> = tag
            .children
            .iter()
            .flat_map(|node| match node {
                Node::Text(text) => text.parts.as_slice(),
                _ => &[],
            })
            .collect();
        assert!(parts.iter().any(|expr| matches!(expr, Expr::Binding{name,path} if name == "record" && path == &["title"])));
        assert!(
            parts
                .iter()
                .any(|expr| matches!(expr, Expr::Slot{slot,..} if slot.ends_with(".prefix")))
        );
    }
    let component = model
        .components
        .iter()
        .find(|c| c.name == "Rows")
        .expect("Rows");
    let mut queue = vec![&component.root];
    let mut invoked = vec![];
    while let Some(node) = queue.pop() {
        if let Node::Invoke(invocation) = node {
            invoked.push(&invocation.callee);
        }
        queue.extend(node.children());
    }
    assert!(
        invoked
            .iter()
            .any(|callee| matches!(callee,Expr::Item{path,..} if path == &["paint"]))
    );
    assert!(
        invoked
            .iter()
            .any(|callee| matches!(callee,Expr::Slot{slot,..} if slot.ends_with(".compact")))
    );
}

#[test]
fn template_parameter_shadows_the_outer_prop_and_handlers_remain_inert() {
    let fixture = tempfile::tempdir().expect("temporary fixture");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
type Entry = { title: string }
type Props = { renderEntry: (entry: Entry) => React.ReactNode, onChoose: (entry: Entry) => void }
function View({renderEntry, onChoose}: Props) {
  return <div>{renderEntry({title:"inner"})}</div>
}
export default function App({entry}: {entry: Entry}) {
  return <View renderEntry={(entry) => <span>{entry.title}</span>}
               onChoose={(entry) => <b>{entry.title}</b>} />
}"#,
    )
    .expect("write fixture");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid shadowed parameter");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let Node::Instance(view) = &app.root else {
        panic!("View instance")
    };
    assert!(!matches!(
        view.props.get("onChoose"),
        Some(Expr::Template { .. })
    ));
    let Expr::Template { node } = &view.props["renderEntry"] else {
        panic!("renderEntry")
    };
    let Node::RenderFunction(callback) = node.as_ref() else {
        panic!("function")
    };
    let Node::Element(element) = &callback.children[0] else {
        panic!("span")
    };
    let Node::Text(text) = &element.children[0] else {
        panic!("entry title")
    };
    assert!(
        matches!(text.parts.as_slice(),[Expr::Binding{name,path}] if name=="entry" && path==&["title"])
    );
}

#[test]
fn direct_component_jsx_props_are_node_values_and_navigation_is_not_a_screen_edge() {
    let fixture = tempfile::tempdir().expect("temporary fixture");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
function Inner({label}: {label: string}) { return <strong>{label}</strong> }
function Host({content}: {content: React.ReactNode}) { return <section>{content}</section> }
export default function App() {
  return <Host content={<Inner label="passed" />} />;
}"#,
    )
    .expect("write fixture");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid direct JSX prop");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let Node::Instance(host) = &app.root else {
        panic!("Host instance")
    };
    let host_component = model
        .components
        .iter()
        .find(|c| c.name == "Host")
        .expect("Host component");
    assert_eq!(
        host_component
            .slots
            .iter()
            .find(|slot| slot.name == "content")
            .map(|slot| &slot.ty),
        Some(&m::TypeRef::Node)
    );
    let Expr::NodeValue { node } = &host.props["content"] else {
        panic!("content node value")
    };
    assert!(
        matches!(node.as_ref(), Node::Instance(instance) if instance.component.ends_with("#Inner"))
    );
}

#[test]
fn conditional_jsx_const_props_are_conditional_node_values() {
    let fixture = tempfile::tempdir().expect("temporary fixture");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
function Host({content}: {content: React.ReactNode}) { return <section>{content}</section> }
export default function App({bag}: {bag: {siteKey: string | null}}) {
  const captcha = bag.siteKey ? <strong>enabled</strong> : <em>missing</em>;
  return <Host content={captcha} />;
}"#,
    )
    .expect("write fixture");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid conditional JSX const prop");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    assert!(app.slots.iter().all(|slot| slot.name != "captcha"));
    let Node::Instance(host) = &app.root else {
        panic!("Host instance")
    };
    let Expr::Conditional {
        condition,
        consequent,
        alternate,
    } = &host.props["content"]
    else {
        panic!("conditional content prop: {:?}", host.props)
    };
    assert!(matches!(
        condition.as_ref(),
        Expr::Slot { slot, path } if slot.ends_with(".bag") && path == &["siteKey"]
    ));
    for arm in [consequent.as_ref(), alternate.as_ref()] {
        let Expr::NodeValue { node } = arm else {
            panic!("node value arm")
        };
        assert!(matches!(node.as_ref(), Node::Element(_)));
    }
}

#[test]
fn const_object_destructuring_reads_the_source_object_field() {
    let fixture = tempfile::tempdir().expect("temporary fixture");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
function Notice({error}: {error: string | null}) { return error ? <p>{error}</p> : null }
export default function App({bag}: {bag: {error: string | null}}) {
  const { error } = bag;
  return <Notice error={error} />;
}"#,
    )
    .expect("write fixture");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid destructured prop read");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let Node::Instance(notice) = &app.root else {
        panic!("Notice instance")
    };
    assert!(matches!(
        &notice.props["error"],
        Expr::Slot { slot, path } if slot.ends_with(".bag") && path == &["error"]
    ));
}

#[test]
fn const_object_destructuring_inlines_bounded_call_results() {
    let fixture = tempfile::tempdir().expect("temporary fixture");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
function counts(items: {done: boolean}[]) {
  return {
    done: items.filter((item) => item.done).length,
    total: items.length,
  };
}
export default function App({items}: {items: {done: boolean}[]}) {
  const { done, total } = counts(items);
  return <p>{done}/{total}</p>;
}"#,
    )
    .expect("write fixture");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid destructured pure call read");
    let text = serde_json::to_string(&model).expect("model json");
    assert!(
        !text.contains("counts(items);\n  return"),
        "destructured result stayed opaque: {text}"
    );
    assert!(text.contains("\"name\":\"filter\""), "{text}");
    assert!(
        text.contains("\"key\":{\"kind\":\"literal\",\"value\":\"done\"}"),
        "{text}"
    );
}

#[test]
fn method_signature_component_props_accept_conditional_jsx_arms() {
    let fixture = tempfile::tempdir().expect("temporary fixture");
    std::fs::write(
        fixture.path().join("App.tsx"),
        r#"
function Widget(props: {siteKey: string; onToken(token: string | null): void}) { return <div /> }
function Missing() { return <em>missing</em> }
function Host({content}: {content: React.ReactNode}) { return <section>{content}</section> }
export default function App({bag}: {bag: {siteKey: string | null; setToken(token: string | null): void}}) {
  const captcha = bag.siteKey ? <Widget siteKey={bag.siteKey} onToken={bag.setToken} /> : <Missing />;
  return <Host content={captcha} />;
}"#,
    )
    .expect("write fixture");
    let model =
        dui_lang_typescript::extract(fixture.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid method signature props");
    let widget = model
        .components
        .iter()
        .find(|c| c.name == "Widget")
        .expect("Widget");
    assert!(
        widget
            .slots
            .iter()
            .any(|slot| { slot.name == "onToken" && slot.ty == m::TypeRef::Function })
    );
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let Node::Instance(host) = &app.root else {
        panic!("Host instance")
    };
    assert!(matches!(&host.props["content"], Expr::Conditional { .. }));
}
