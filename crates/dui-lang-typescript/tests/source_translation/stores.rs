//! Stores and queries that give a component its first state.

use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

#[test]
fn destructured_query_reads_are_slots() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { useQuery } from '@tanstack/react-query'
export default function App() {
  const { data, isPending: pending, isError = false } = useQuery({ queryKey: ['items'] })
  if (pending) return <p>Loading</p>
  if (isError) return <p>Error</p>
  return <ul>{data.map((item) => <li key={item}>{item}</li>)}</ul>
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
    for name in ["data", "pending", "isError"] {
        let slot = app
            .slots
            .iter()
            .find(|slot| slot.name == name)
            .unwrap_or_else(|| panic!("missing {name} slot: {:#?}", app.slots));
        assert_eq!(slot.kind, m::SlotKind::Query);
        assert!(
            slot.source
                .as_deref()
                .is_some_and(|source| source.contains("useQuery"))
        );
    }
}

#[test]
fn scoped_store_providers_preserve_instance_defaults_and_selector_identity() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("App.tsx"),r#"
import {createContext,useContext,useState} from 'react'
import {createStore,useStore} from 'zustand'
import {persist} from 'zustand/middleware'
const Layout=createContext(null)
function initialize(defaults){return createStore()(persist(()=>({...defaults,ready:false}),{name:"layout",skipHydration:true}))}
function read(){const context=useContext(Layout);if(!context)throw Error('provider required');return context}
function useLayout(select){return useStore(read().store,select)}
function Frame({defaults,children}){const [store]=useState(()=>initialize(defaults));const [value]=useState(()=>({store}));return <Layout.Provider value={value}>{children}</Layout.Provider>}
function Page(){const mode=useLayout(s=>s.mode);return <h1>{mode}</h1>}
export default function App(){return <Frame defaults={{mode:"outer"}}><Page/><Frame defaults={{mode:"inner"}}><Page/></Frame><Page/></Frame>}
"#).expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("model");
    m::validate(&model).expect("valid");
    let frame = model
        .components
        .iter()
        .find(|c| c.name == "Frame")
        .expect("Frame");
    let m::Node::Fragment(fragment) = &frame.root else {
        panic!("provider")
    };
    assert_eq!(
        fragment.provides.as_ref().expect("provider value").context,
        "App.tsx#Layout"
    );
    assert!(matches!(
        &frame
            .slots
            .iter()
            .find(|s| s.name == "store")
            .expect("store")
            .initial,
        Some(m::Expr::Record { base: Some(_), .. })
    ));
    let page = model
        .components
        .iter()
        .find(|c| c.name == "Page")
        .expect("Page");
    assert!(
        serde_json::to_string(
            &page
                .slots
                .iter()
                .find(|s| s.name == "mode")
                .expect("mode")
                .initial
        )
        .expect("json")
        .contains("App.tsx#Layout")
    );
}

#[test]
fn store_initializers_with_eager_or_uncertain_hydration_stay_opaque() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("App.tsx"), r#"
import {useState} from 'react'
import {createStore} from 'zustand'
import {persist} from 'zustand/middleware'
export default function App({options, createStore: other}) {
  const [eager] = useState(() => createStore()(persist(() => ({x:1}), {name:"x"})))
  const [ambiguous] = useState(() => createStore()(persist(() => ({x:1}), {skipHydration:true,...options})))
  const [deferred] = useState(() => createStore()(persist(() => ({x:1}), {...options,skipHydration:true})))
  return <main>ready</main>
}"#).expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("model");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    for name in ["eager", "ambiguous"] {
        let slot = app.slots.iter().find(|s| s.name == name).expect("slot");
        assert!(matches!(slot.initial, Some(m::Expr::Opaque { .. })));
    }
    let deferred = app
        .slots
        .iter()
        .find(|s| s.name == "deferred")
        .expect("deferred");
    assert!(matches!(deferred.initial, Some(m::Expr::Record { .. })));
}

#[test]
fn query_hooks_require_a_literal_width_and_a_proven_client_snapshot() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("modes.ts"),r#"
import {useSyncExternalStore as listen} from 'react';
export function available(query:string) {return listen(subscribe, () => window.matchMedia(query).matches, () => false)}
export function unrelated(query:string) {return true}
"#).expect("hooks");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import {available,unrelated} from './modes';
export default function App({query}){
  const wide=available('(min-width: 53rem)');
  const narrow=available('(width < 710px)');
  const dynamic=available(query);
  const color=available('(color-gamut: p3)');
  const coincidence=unrelated('(min-width: 1px)');
  return <section>{wide ? <p>Wide ledger</p>: <p>Compact ledger</p>}</section>
}"#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("model");
    let slots = &model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App")
        .slots;
    for name in ["wide", "narrow"] {
        assert!(matches!(
            slots.iter().find(|s| s.name == name).expect(name).initial,
            Some(m::Expr::ViewportMatches { .. })
        ));
    }
    for name in ["dynamic", "color", "coincidence"] {
        assert!(!matches!(
            slots.iter().find(|s| s.name == name).expect(name).initial,
            Some(m::Expr::ViewportMatches { .. })
        ));
    }
}
