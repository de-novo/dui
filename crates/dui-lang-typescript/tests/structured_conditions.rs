use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::{fs, path::Path};

fn app(model: &m::SourceModel) -> &m::Component {
    model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App")
}

#[test]
fn local_const_shadowing_props_is_inlined_in_structured_conditions() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
declare function useRail(): {unassignedHome: boolean};
function ShellFrame({title}: {title?: string}) { return <main>{title}</main> }
export default function App(props: {title?: string}) {
  const rail = useRail();
  const title = rail.unassignedHome ? undefined : props.title;
  return <ShellFrame {...(title !== undefined ? {title} : {})} />
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let root = serde_json::to_value(&app(&model).root).expect("json");
    let text = serde_json::to_string(&root).expect("text");
    assert!(text.contains("\"operator\":\"!==\""), "{text}");
    assert!(text.contains("\"kind\":\"conditional\""), "{text}");
    assert!(text.contains("unassignedHome"), "{text}");
    assert!(!text.contains("title !== undefined"), "{text}");
}

#[test]
fn conditional_jsx_consts_are_nodes_in_nested_render_arms() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
function Menu({label}:{label:string}) { return <button>{label}</button> }
export default function App({org,teams}:{org?:{name:string}|null,teams:unknown[]}) {
  const menu = org ? <Menu label={org.name}/> : null;
  return <>{teams.length > 0 ? menu : <span>empty</span>}</>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let root = serde_json::to_value(&app(&model).root).expect("json");
    let text = serde_json::to_string(&root).expect("text");
    assert!(text.contains("App.tsx#Menu"), "{text}");
    assert!(!text.contains("\"text\":\"menu\""), "{text}");
}

#[test]
fn single_switch_project_functions_lower_to_conditional_expressions() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("App.tsx"), r#"
function label(kind:string,labels:{team:string,personal:string}) {
  switch(kind) { case "team": return labels.team; case "personal": return labels.personal; }
}
export default function App({kind}:{kind:string}) {
  const labels = {personal:"Personal",team:"Team"};
  return <main>{label(kind,labels)}{(["personal","team"] as const).map((item) => <span key={item}>{label(item,labels)}</span>)}</main>
}
"#).expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let root = serde_json::to_value(&app(&model).root).expect("json");
    let text = serde_json::to_string(&root).expect("text");
    assert!(!text.contains("label(kind,labels)"), "{text}");
    assert!(!text.contains("label(item,labels)"), "{text}");
    assert!(
        text.matches("\"kind\":\"conditional\"").count() >= 2,
        "{text}"
    );
    assert!(!text.contains("\"text\":\"labels\""), "{text}");
    assert!(text.contains("\"team\":\"Team\""), "{text}");
    assert!(text.contains("\"personal\":\"Personal\""), "{text}");
}

#[test]
fn intrinsic_conditional_spread_is_ordered_additive_prop_source() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
export default function App({error,onRetry}:{error:string,onRetry?:() => void}) {
  return <span className="max-w-56 truncate" {...(onRetry ? { title: error } : {})}>failed</span>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let root = serde_json::to_value(&app(&model).root).expect("json");
    assert_eq!(root["kind"], "element", "{root}");
    let sources = root["propSources"].as_array().expect("propSources");
    assert_eq!(sources.len(), 2, "{root}");
    assert!(
        serde_json::to_string(&sources[1])
            .expect("text")
            .contains("title"),
        "{root}"
    );
}

#[test]
fn string_concatenation_inlines_immutable_local_values() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
export default function App({selectedId,diffActive,diffsByPath,screens}:{
  selectedId?: string;
  diffActive: boolean;
  diffsByPath: Record<string, {kind:string}|undefined>;
  screens: Array<{id:string,path:string}>;
}) {
  return <div>{screens.map((screen) => {
    const screenDiff = diffActive ? diffsByPath[screen.path] : undefined;
    return <article key={screen.id} className={
      "card" +
      (selectedId === screen.id ? " selected" : "") +
      (screenDiff ? ` diff-${screenDiff.kind}` : "")
    } />
  })}</div>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let root = serde_json::to_value(&app(&model).root).expect("json");
    let text = serde_json::to_string(&root).expect("text");
    assert!(text.contains(r#""operator":"+""#), "{text}");
    assert!(text.contains(r#""kind":"conditional""#), "{text}");
    assert!(text.contains("diffActive"), "{text}");
    assert!(text.contains("diffsByPath"), "{text}");
    let class_text =
        serde_json::to_string(&root["children"][0]["children"][0]["props"]["className"])
            .expect("class");
    assert!(!class_text.contains("screenDiff"), "{class_text}");
    assert!(!class_text.contains(r#""kind":"opaque""#), "{class_text}");
}
