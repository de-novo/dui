use dui_core::source_model as m;
use dui_lang_typescript::extract;
use serde_json::json;
use std::{fs, path::Path};

fn component<'a>(model: &'a m::SourceModel, name: &str) -> &'a m::Component {
    model
        .components
        .iter()
        .find(|c| c.name == name)
        .expect("component")
}
fn slot<'a>(component: &'a m::Component, name: &str) -> &'a m::Slot {
    component
        .slots
        .iter()
        .find(|s| s.name == name)
        .expect("slot")
}

#[test]
fn resize_observer_hook_marks_measurements_and_lowers_finite_derivation() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import {useLayoutEffect,useRef,useState} from 'react';
function useElementWidth(ref: React.RefObject<HTMLElement|null>) {
  const [width,setWidth]=useState<number|null>(null);
  useLayoutEffect(()=>{
    if (!ref.current) return;
    const observer=new ResizeObserver((entries)=>setWidth(entries[0].contentRect.width));
    observer.observe(ref.current);
    return ()=>observer.disconnect();
  },[ref]);
  return width;
}
function shellWidthOf(px:number|null) { return px === null || px < 640 ? 'mobile' : 'wide'; }
function tabBarSlot(mobile:boolean,judging:boolean,peek:boolean): 'none'|'tabs'|'handle' {
  if (!mobile) return 'none';
  return judging && !peek ? 'handle' : 'tabs';
}
export default function Shell(){
  const shellRef=useRef<HTMLElement|null>(null);
  const shellPx=useElementWidth(shellRef);
  const width=shellPx === null ? 'wide' : shellWidthOf(shellPx);
  const mobile=width === 'mobile';
  const [hides]=useState(0);
  const [peek]=useState(false);
  const judging=mobile && hides > 0;
  const slot=tabBarSlot(mobile,judging,peek);
  return <main data-width={width} data-slot={slot} />
}
"#,
    )
    .expect("app");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let shell = component(&model, "Shell");
    let shell_px = slot(shell, "shellPx");
    assert_eq!(
        shell_px
            .measurement
            .as_ref()
            .and_then(|m| m.first_render.as_ref()),
        Some(&m::Expr::Literal { value: json!(null) })
    );
    let width = slot(shell, "width");
    let measurement = width.measurement.as_ref().expect("width measurement");
    assert_eq!(
        measurement.first_render,
        Some(m::Expr::Literal {
            value: json!("wide")
        })
    );
    assert!(
        measurement
            .depends_on
            .iter()
            .any(|id| id.ends_with("Shell.shellPx"))
    );
    let slot = slot(shell, "slot");
    assert!(slot.measurement.is_some());
    assert!(
        matches!(
            slot.initial,
            Some(m::Expr::Conditional { .. } | m::Expr::Call { .. })
        ),
        "tabBarSlot must lower as bounded pure control flow: {:?}",
        slot.initial
    );
}

#[test]
fn unmeasured_binary_state_is_not_marked_as_element_measurement() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import {useState} from 'react';
export default function App(){
  const [count]=useState(0);
  const empty=count === 0;
  return <main>{String(empty)}</main>
}
"#,
    )
    .expect("app");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = component(&model, "App");
    assert_eq!(slot(app, "empty").measurement, None);
}
