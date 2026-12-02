use dui_core::source_model as m;
use dui_lang_typescript::extract;
use serde_json::json;
use std::{fs, path::Path};

fn component<'a>(model: &'a m::SourceModel, name: &str) -> &'a m::Component {
    model
        .components
        .iter()
        .find(|c| c.name == name)
        .expect(name)
}

fn binary<'a>(expr: &'a m::Expr) -> (&'a str, &'a m::Expr, &'a m::Expr) {
    let m::Expr::Binary {
        operator,
        left,
        right,
    } = expr
    else {
        panic!("not binary: {expr:?}");
    };
    (operator, left, right)
}

#[test]
fn undefined_and_null_comparisons_are_structured_in_conditional_spreads() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("mutated.ts"),
        r#"
const active: {current: string | null} = {current: null};
export function mutated(): boolean { return active.current !== null; }
active.current = 'later';
"#,
    )
    .expect("mutated");
    fs::write(dir.path().join("App.tsx"), r#"
function Target(props: {a?: unknown,b?: unknown,c?: unknown,d?: unknown,e?: unknown,f?: unknown}) { return <div /> }
export default function App({x}: {x?: string}) {
 return <Target
  {...(x === undefined ? {a:1} : {})}
  {...(x !== undefined ? {b:1} : {})}
  {...(x == null ? {c:1} : {})}
  {...(x != null ? {d:1} : {})}
  {...(x === null ? {e:1} : {})}
  {...(x !== null ? {f:1} : {})}
 />
}
"#).expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = component(&model, "App");
    let m::Node::Instance(target) = &app.root else {
        panic!("instance")
    };
    let expected = [
        ("===", true),
        ("!==", true),
        ("==", false),
        ("!=", false),
        ("===", false),
        ("!==", false),
    ];
    assert_eq!(target.prop_sources.len(), expected.len());
    for (source, (operator, undefined)) in target.prop_sources.iter().zip(expected) {
        let m::Expr::Conditional { condition, .. } = source else {
            panic!("conditional")
        };
        let (actual, left, right) = binary(condition);
        assert_eq!(actual, operator);
        assert!(matches!(left, m::Expr::Slot { .. }));
        if undefined {
            assert!(matches!(right, m::Expr::Undefined), "{right:?}");
        } else {
            assert!(
                matches!(right, m::Expr::Literal { value } if value.is_null()),
                "{right:?}"
            );
        }
    }
}

#[test]
fn direct_module_state_calls_become_external_slots_with_first_visit_values() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("state.ts"),
        r#"
export type Sync = {current: string | null};
const active: Sync = {current: null};
const failures = new WeakSet<object>();
export function activeSync(): string | null { return active.current; }
export function failed(): boolean {
 const sync = activeSync();
 return sync !== null && failures.has({});
}
export function missing(): boolean { return failures.has(activeSync()); }
"#,
    )
    .expect("state");
    fs::write(dir.path().join("App.tsx"), r#"
import {failed, missing} from './state';
import {mutated} from './mutated';
export default function App(){
 return <main>{failed() ? <b>F</b> : null}{missing() ? <b>M</b> : null}{mutated() ? <b>X</b> : null}</main>
}
"#).expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = component(&model, "App");
    let first: Vec<_> = app
        .slots
        .iter()
        .filter(|slot| slot.name.starts_with("$firstVisit:"))
        .collect();
    assert_eq!(
        first.len(),
        2,
        "mutated module state stays unproven: {:#?}",
        app.slots
    );
    assert!(first.iter().all(|slot| slot.first_visit
        == Some(m::Expr::Literal {
            value: json!(false)
        })));
    assert!(first.iter().all(|slot| slot.kind == m::SlotKind::External));
    assert!(first.iter().all(|slot| slot.initial.is_none()));
    let json = serde_json::to_value(&app.root).expect("root json");
    let text = json.to_string();
    assert!(text.contains("$firstVisit:failed"), "{text}");
    assert!(text.contains("$firstVisit:missing"), "{text}");
    assert!(!text.contains("$firstVisit:mutated"), "{text}");
}
