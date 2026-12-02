use dui_core::source_model as m;
use dui_lang_typescript::extract;
use serde_json::{Value, json};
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
fn direct_and_wrapper_store_snapshots_use_the_client_snapshot() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("store.ts"),
        r#"
import {useSyncExternalStore} from 'react';
const initial = {rows: [], status: "loading", count: 0, note: null};
let state = initial;
export function subscribe(listener: () => void) { return () => {}; }
export function snapshot() { return state; }
export function useRows() { return useSyncExternalStore(subscribe, snapshot, snapshot); }
export function closed() { return true; }
export function useClosed() { return useSyncExternalStore(subscribe, () => false, () => true); }
"#,
    )
    .expect("store");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import {useSyncExternalStore} from 'react';
import {useRows,useClosed,subscribe,closed} from './store';
export default function App(){
 const rows=useRows();
 const palette=useSyncExternalStore(subscribe, closed, () => false);
 return <main>{String(rows.count)}{String(palette)}</main>
}
"#,
    )
    .expect("app");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = component(&model, "App");
    assert_eq!(
        slot(app, "rows").first_visit,
        Some(m::Expr::Literal {
            value: json!({"rows":[],"status":"loading","count":0,"note":null})
        })
    );
    assert_eq!(
        slot(app, "palette").first_visit,
        Some(m::Expr::Literal { value: json!(true) })
    );
    assert!(slot(app, "rows").initial.is_none());
}

#[test]
fn unproven_and_server_only_snapshots_are_not_first_visit_values() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import {useSyncExternalStore} from 'react';
declare function subscribe(listener:()=>void):()=>void;
declare function dynamic(): boolean;
export default function App(){
 const serverOnly=useSyncExternalStore(subscribe, dynamic, () => false);
 const fresh=useSyncExternalStore(subscribe, () => ({"rows": []}), () => null);
 return <main>{String(serverOnly)}{JSON.stringify(fresh)}</main>
}
"#,
    )
    .expect("app");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = component(&model, "App");
    assert_eq!(slot(app, "serverOnly").first_visit, None);
}

fn install_zustand(dir: &tempfile::TempDir, version: &str) {
    let package = dir.path().join("node_modules/zustand");
    fs::create_dir_all(&package).expect("package dir");
    fs::write(
        package.join("package.json"),
        format!(r#"{{"name":"zustand","version":"{version}"}}"#),
    )
    .expect("package manifest");
}

#[test]
fn zustand_create_selectors_prove_first_visit_literals_only_when_installed_and_in_range() {
    let dir = tempfile::tempdir().expect("project");
    install_zustand(&dir, "5.1.0");
    fs::write(
        dir.path().join("store.ts"),
        r#"
import {create} from 'zustand';
import {persist} from 'zustand/middleware';
export const useWorkbench = create<{overlay:'help'|'notifications'|null,teamId:string|null,count:number}>((set)=>({
  overlay: null,
  teamId: null,
  count: 0,
  setOverlay: (overlay) => set({overlay}),
}));
export const useChat = create<{open:boolean}>()(persist((set)=>({open:false,setOpen:(open)=>set({open})}),{name:'chat'}));
"#,
    )
    .expect("store");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import {useWorkbench,useChat} from './store';
const selectTeam = (state:{teamId:string|null}) => state.teamId;
export default function App(){
 const overlay=useWorkbench((state)=>state.overlay);
 const team=useWorkbench(selectTeam);
 const open=useChat((state)=>state.open);
 return <main>{String(overlay)}{String(team)}{String(open)}</main>
}
"#,
    )
    .expect("app");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = component(&model, "App");
    for (name, expected) in [
        ("overlay", Value::Null),
        ("team", Value::Null),
        ("open", json!(false)),
    ] {
        assert_eq!(
            slot(app, name).first_visit,
            Some(m::Expr::Literal { value: expected }),
            "{name}"
        );
    }
}

#[test]
fn zustand_proof_requires_the_versioned_installed_rule_and_static_persist_options() {
    for (version, options, expect_proven) in [
        ("4.6.0", r#"{name:'chat'}"#, false),
        (
            "5.1.0",
            r#"{name:'chat',storage:createJSONStorage(() => sessionStorage)}"#,
            false,
        ),
        ("5.1.0", r#"{name:'chat',skipHydration:true}"#, true),
    ] {
        let dir = tempfile::tempdir().expect("project");
        install_zustand(&dir, version);
        fs::write(
            dir.path().join("store.ts"),
            format!(
                r#"
import {{create}} from 'zustand';
import {{persist,createJSONStorage}} from 'zustand/middleware';
export const useChat = create()(
  persist((set)=>({{open:false,setOpen:(open)=>set({{open}})}}),{options})
);
"#
            ),
        )
        .expect("store");
        fs::write(
            dir.path().join("App.tsx"),
            r#"
import {useChat} from './store';
export default function App(){ const open=useChat((state)=>state.open); return <main>{String(open)}</main> }
"#,
        )
        .expect("app");
        let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
        let app = component(&model, "App");
        assert_eq!(
            slot(app, "open").first_visit.is_some(),
            expect_proven,
            "{version} {options}"
        );
    }
}
