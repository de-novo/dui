//! Props: defaults, aliases, records and spreads.

use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

#[test]
fn unused_declared_props_preserve_composed_children() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
type FrameInputs = { children: React.ReactNode; telemetry: string };
function Frame({ children }: FrameInputs) { return <section>{children}</section> }
const extra = {telemetry:"known"};
export default function App() { return <main>
  <Frame telemetry="known"><div>explicit</div></Frame>
  <Frame {...extra}><div>spread</div></Frame>
  <Frame unknown="unknown"><div>unsupported</div></Frame>
</main> }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let m::Node::Element(el) = &app.root else {
        panic!("root")
    };
    assert!(matches!(
        el.children.as_slice(),
        [
            m::Node::Instance(_),
            m::Node::Instance(_),
            m::Node::Placeholder(_)
        ]
    ));
}

#[test]
fn readonly_props_forward_through_a_closed_record_with_overrides() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("App.tsx"),r#"
import { Box } from "@fixture/box";
type Inputs = Readonly<{ title: string; children: React.ReactNode }>;
function Panel(input: Inputs) { return <article><h2>{input.title}</h2>{input.children}</article> }
function Forward(input: Inputs) {
  const title = input.title;
  const forwarded = {...input, title};
  return <Panel {...forwarded}>{input.children}</Panel>
}
function RestView({ title, ...options }: Inputs) {return <section>{options.muted ? title : options.children}</section>}
function Outer(input: Inputs) { return <Box {...unknownOptions()}><Panel title="Visible">{input.children}</Panel></Box> }
function Leaf() { return <Box {...unknownOptions()}/> }
function Same(input: Inputs) {
  const body = <article>{input.children}</article>;
  if (flag()) { return body; }
  return body;
}
function Escaped(input: Inputs) {
  const props = {...input, title: "before"};
  change(props);
  return <Panel {...props}/>
}
export default function App(){return <Forward title="Activity">Recent events</Forward>}
"#).expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let find = |name| {
        model
            .components
            .iter()
            .find(|c| c.name == name)
            .expect("component")
    };
    assert_eq!(
        find("Forward")
            .slots
            .iter()
            .filter(|s| s.kind == m::SlotKind::Prop)
            .count(),
        2
    );
    let m::Node::Instance(instance) = &find("Forward").root else {
        panic!("forwarded instance")
    };
    assert!(
        !instance.props.contains_key("title"),
        "a spread record is ordered evidence rather than a trailing named prop"
    );
    assert_eq!(instance.prop_sources.len(), 1);
    assert!(matches!(
        object_props(&instance.prop_sources[0]).get("title"),
        Some(m::Expr::Slot { .. })
    ));
    let m::Node::Element(rest) = &find("RestView").root else {
        panic!("rest view")
    };
    let m::Node::Branch(branch) = &rest.children[0] else {
        panic!("rest gate")
    };
    assert!(
        matches!(&branch.on,m::Expr::Slot{slot,path} if slot.ends_with("...options") && path==&["muted"])
    );
    let m::Node::Element(outer) = &find("Outer").root else {
        panic!("external wrapper")
    };
    assert_eq!(outer.module.as_deref(), Some("@fixture/box"));
    assert!(matches!(outer.children.as_slice(), [m::Node::Instance(_)]));
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "unresolved-external-props")
    );
    assert!(matches!(find("Leaf").root, m::Node::Placeholder(_)));
    assert!(matches!(find("Same").root, m::Node::Element(_)));
    assert!(matches!(find("Escaped").root, m::Node::Placeholder(_)));
}

#[test]
fn optional_member_and_subscript_preserve_known_nullish_receivers() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("Queue.tsx"),
        r#"
      export default function Queue({ result, keyName }: { result: any; keyName: string }) {
        const selected = result?.pages?.[keyName];
        if (!selected?.items?.length) return <strong>Queue pending</strong>;
        return <span>{selected.items.length}</span>;
      }
    "#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("Queue.tsx")).expect("extract");
    let queue = model
        .components
        .iter()
        .find(|c| c.name == "Queue")
        .expect("component");
    let selected = queue
        .slots
        .iter()
        .find(|s| s.name == "selected")
        .expect("slot");
    let value = serde_json::to_value(&selected.initial).expect("derived expression");
    assert_eq!(value["kind"], "optionalIndex");
    assert_eq!(value["object"]["kind"], "optionalIndex");
    assert!(
        serde_json::to_string(&queue.root)
            .expect("root")
            .contains("optionalIndex")
    );
}

fn element_text(node: &m::Node) -> String {
    match node {
        m::Node::Text(text) => text
            .parts
            .iter()
            .filter_map(|part| match part {
                m::Expr::Literal { value } => value.as_str().map(str::trim).map(str::to_owned),
                _ => None,
            })
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(""),
        m::Node::Element(element) => element
            .children
            .iter()
            .map(element_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        m::Node::Instance(instance) => instance
            .children
            .iter()
            .map(element_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

fn object_props(expr: &m::Expr) -> &std::collections::BTreeMap<String, m::Expr> {
    match expr {
        m::Expr::Object { properties } => properties,
        other => panic!("expected object, got {other:?}"),
    }
}

#[test]
fn conditional_object_spreads_keep_authored_children_and_source_order() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
function Frame({ children, tone, label }: { children?: React.ReactNode; tone?: string; label?: string }) {
  return <article><h2>{label}</h2><p>{tone}</p>{children}</article>;
}
export default function App({ compact, extra }: { compact: boolean; extra: Record<string, unknown> }) {
  const quiet = compact ? { tone: "quiet" } : {};
  return <main>
    <Frame label="Kept" {...(compact ? { tone: "quiet" } : {})}>
      <h1>Train timetable</h1>
    </Frame>
    <Frame {...(compact ? { tone: "quiet" } : { tone: "loud" })} label="After">
      <h1>Known branch</h1>
    </Frame>
    <Frame label="Before" {...(compact ? { tone: "quiet" } : extra)}>
      <h1>Unknown branch</h1>
    </Frame>
    <Frame {...(compact ? { label: "Same", tone: "quiet" } : { label: "Same", tone: "loud" })}>
      <h1>Both keys</h1>
    </Frame>
    <Frame {...(compact ? { children: "Spread child", tone: "quiet" } : { tone: "loud" })}>
      <h1>Explicit child</h1>
    </Frame>
    <Frame {...quiet}>
      <h1>Const spread</h1>
    </Frame>
  </main>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(root) = &app.root else {
        panic!("root");
    };
    let frames: Vec<_> = root
        .children
        .iter()
        .filter_map(|node| match node {
            m::Node::Instance(instance) => Some(instance),
            _ => None,
        })
        .collect();
    assert_eq!(
        frames.len(),
        6,
        "every conditional spread stays an instance"
    );
    assert!(model.components.iter().any(|component| {
        component.name == "Frame" && component.slots.iter().any(|slot| slot.name == "children")
    }));

    let timetable = frames[0];
    assert_eq!(
        element_text(&m::Node::Instance(timetable.clone())),
        "Train timetable"
    );
    assert!(timetable.props.is_empty());
    let kept = object_props(&timetable.prop_sources[0]);
    assert_eq!(
        kept.get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Kept")
        })
    );
    let m::Expr::Conditional {
        condition,
        consequent,
        alternate,
    } = &timetable.prop_sources[1]
    else {
        panic!("present/absent spread");
    };
    assert!(matches!(condition.as_ref(), m::Expr::Slot { slot, .. } if slot.ends_with(".compact")));
    assert_eq!(
        object_props(consequent).get("tone"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("quiet")
        })
    );
    assert!(
        object_props(alternate).is_empty(),
        "absent arm adds no keys"
    );

    let known = frames[1];
    assert_eq!(
        element_text(&m::Node::Instance(known.clone())),
        "Known branch"
    );
    assert_eq!(
        known.props.get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("After")
        }),
        "a later explicit prop overrides both arms"
    );
    let m::Expr::Conditional {
        consequent,
        alternate,
        ..
    } = &known.prop_sources[0]
    else {
        panic!("known arms");
    };
    assert_eq!(
        object_props(consequent).get("tone"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("quiet")
        })
    );
    assert_eq!(
        object_props(alternate).get("tone"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("loud")
        })
    );

    let unknown = frames[2];
    assert_eq!(
        element_text(&m::Node::Instance(unknown.clone())),
        "Unknown branch"
    );
    assert_eq!(
        object_props(&unknown.prop_sources[0]).get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Before")
        })
    );
    let m::Expr::Conditional {
        consequent,
        alternate,
        ..
    } = &unknown.prop_sources[1]
    else {
        panic!("unknown arm");
    };
    assert!(matches!(
        object_props(consequent).get("tone"),
        Some(m::Expr::Literal { .. })
    ));
    assert!(
        matches!(alternate.as_ref(), m::Expr::Slot { slot, .. } if slot.ends_with(".extra")),
        "the unknown arm stays a slot read"
    );

    let both = frames[3];
    assert_eq!(element_text(&m::Node::Instance(both.clone())), "Both keys");
    let m::Expr::Conditional {
        consequent,
        alternate,
        ..
    } = &both.prop_sources[0]
    else {
        panic!("both keys");
    };
    for arm in [consequent.as_ref(), alternate.as_ref()] {
        assert_eq!(
            object_props(arm).get("label"),
            Some(&m::Expr::Literal {
                value: serde_json::json!("Same")
            })
        );
    }
    assert_ne!(
        object_props(consequent).get("tone"),
        object_props(alternate).get("tone")
    );

    let explicit = frames[4];
    assert_eq!(
        element_text(&m::Node::Instance(explicit.clone())),
        "Explicit child"
    );
    let m::Expr::Conditional { consequent, .. } = &explicit.prop_sources[0] else {
        panic!("explicit child");
    };
    assert_eq!(
        object_props(consequent).get("children"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Spread child")
        }),
        "the spread still records its children value"
    );
    assert!(
        explicit
            .children
            .iter()
            .any(|child| element_text(child) == "Explicit child"),
        "authored JSX children stay on the instance"
    );

    let via_const = frames[5];
    assert_eq!(
        element_text(&m::Node::Instance(via_const.clone())),
        "Const spread"
    );
    assert!(matches!(
        &via_const.prop_sources[0],
        m::Expr::Conditional { consequent, alternate, .. }
            if object_props(consequent).contains_key("tone") && object_props(alternate).is_empty()
    ));
}

#[test]
fn static_object_spreads_keep_jsx_attribute_order() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"const spread = { label: "Spread", title: "Title" };
function Label({ label, ...rest }: { label?: string; title?: string }) {
  return <strong {...rest}>{label}</strong>;
}
export default function App() {
  return <main>
    <Label label="Before" {...spread} label="After" />
    <Label {...spread} label="OnlyAfter" />
  </main>;
}
"#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(root) = &app.root else {
        panic!("root")
    };
    let instances: Vec<_> = root
        .children
        .iter()
        .filter_map(|node| match node {
            m::Node::Instance(instance) => Some(instance),
            _ => None,
        })
        .collect();
    assert_eq!(instances.len(), 2);

    let first = instances[0];
    assert_eq!(
        first.props.get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("After")
        }),
        "the unordered tail is still the final named attribute"
    );
    assert_eq!(first.prop_sources.len(), 2, "{:#?}", first.prop_sources);
    assert_eq!(
        object_props(&first.prop_sources[0]).get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Before")
        })
    );
    let m::Expr::Literal { value } = &first.prop_sources[1] else {
        panic!("static object spread must stay one ordered source")
    };
    assert_eq!(value["label"], serde_json::json!("Spread"));

    let second = instances[1];
    assert_eq!(second.prop_sources.len(), 1, "{:#?}", second.prop_sources);
    assert!(matches!(second.prop_sources[0], m::Expr::Literal { .. }));
    assert_eq!(
        second.props.get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("OnlyAfter")
        }),
        "the trailing named prop is applied after every ordered source"
    );
}

#[test]
fn jsx_prop_templates_around_spreads_have_unique_node_ids() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"const spread = { tone: "quiet" };
function Label({ leading, trigger, tone }: { leading?: React.ReactNode; trigger?: React.ReactNode; tone?: string }) {
  return <strong data-tone={tone}>{leading}{trigger}</strong>;
}
export default function App() {
  return <Label leading={<em>Before</em>} {...spread} trigger={<button>After</button>} />;
}
"#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("prop templates must be materialized only once");

    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Instance(instance) = &app.root else {
        panic!("Label instance")
    };
    assert!(
        object_props(&instance.prop_sources[0]).contains_key("leading"),
        "the pre-spread template stays in the first ordered source"
    );
    assert!(
        instance.props.contains_key("trigger"),
        "the post-spread template stays the trailing named prop"
    );
    assert_eq!(
        instance.prop_sources.len(),
        2,
        "the tail is represented once by props, not cloned into propSources: {:#?}",
        instance.prop_sources
    );
}

#[test]
fn named_prop_aliases_preserve_public_calls_local_reads_and_defaults() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("App.tsx"), r#"
function Notice({tone: shade = "soft", heading: title = shade, ...rest}: { tone?: string; heading?: string }) {
  const tone = shade;
  return <section {...rest}><strong>{title}</strong><i>{shade}</i><small>{tone}</small></section>;
}
export default function App(){ return <main><Notice tone="loud" heading="Ready" /><Notice /></main>; }
    "#).expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let notice = model
        .components
        .iter()
        .find(|c| c.name == "Notice")
        .expect("Notice");
    let shade = notice
        .slots
        .iter()
        .find(|s| s.name == "tone")
        .expect("public tone");
    let title = notice
        .slots
        .iter()
        .find(|s| s.name == "heading")
        .expect("public heading");
    assert!(matches!(&shade.initial, Some(m::Expr::Literal{value}) if value=="soft"));
    assert!(
        matches!(&title.initial, Some(m::Expr::Slot{slot,path}) if slot==&shade.id && path.is_empty())
    );
    assert!(
        notice
            .slots
            .iter()
            .all(|s| s.name != "shade" && s.name != "title")
    );
    assert!(notice.slots.iter().any(|slot| slot.name == "local:tone"));
    let tree = serde_json::to_string(&notice.root).expect("tree");
    assert!(tree.contains(&shade.id) && tree.contains(&title.id));
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let m::Node::Element(root) = &app.root else {
        panic!("main")
    };
    assert!(
        matches!(&root.children[0],m::Node::Instance(call) if call.props.contains_key("tone") && call.props.contains_key("heading"))
    );
    assert!(matches!(&root.children[1], m::Node::Instance(_)));
}

#[test]
fn repeated_destructured_prop_is_diagnosed_without_invalidating_the_model() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
function Note({ label: first = "One", label: second = "Two" }: { label?: string }) {
    return <p>{first} {second}</p>;
}
export default function App() { return <Note label="Shared" />; }
    "#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "repeated-destructured-prop")
    );
}

#[test]
fn merged_typescript_interfaces_produce_one_item_schema() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("model.ts"),
        "export interface Options { font: string; }\nexport interface Options { font: string; ligatures: boolean; }\n",
    )
    .expect("model");
    fs::write(
        dir.path().join("App.tsx"),
        "import type { Options } from './model';\nexport default function App(_props: { opts?: Options }) { return <div>Hi</div>; }\n",
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let schemas: Vec<_> = model
        .item_schemas
        .iter()
        .filter(|s| s.id == "model.ts#Options")
        .collect();
    assert_eq!(schemas.len(), 1);
    let field_names: Vec<&str> = schemas[0].fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(field_names, vec!["font", "ligatures"]);
}
