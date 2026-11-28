use dui_core::source_model::{Expr, Origin};
use dui_lang_typescript::extract;
use std::{fs, path::Path};

#[test]
fn closed_query_fixtures_are_stable_and_network_queries_remain_unknown() {
    let project = tempfile::tempdir().expect("fixture");
    fs::write(
        project.path().join("records.ts"),
        r#"export const sample = [{ badge: "Raven" }, { badge: "Pine" }];"#,
    )
    .expect("rows");
    fs::write(
        project.path().join("App.tsx"),
        r#"
import {sample} from "./records";
import {useQuery} from "@tanstack/react-query";
export default function App() {
  const collection = useQuery({queryKey:["inventory"], queryFn:()=>sample});
  const remote = useQuery({queryKey:["inventory"], queryFn:()=>fetch("/inventory")});
  const shadow = useQuery({queryKey:["inventory"], queryFn:(sample)=>sample});
  const guarded = useQuery({queryKey:["inventory"], queryFn:()=>{if(window.redirect)return []; return sample;}});
  const spread = useQuery({queryKey:["inventory"], queryFn:()=>sample, ...options});
  const disabled = useQuery({queryKey:["inventory"], enabled:false, queryFn:()=>sample});
  return <p>{collection.data}</p>
}"#,
    )
    .expect("entry");
    let model = extract(project.path(), Path::new("App.tsx")).expect("extract");
    assert_eq!(
        model,
        extract(project.path(), Path::new("App.tsx")).expect("repeat")
    );
    let slots = &model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App")
        .slots;
    let collection = slots
        .iter()
        .find(|s| s.name == "collection")
        .expect("fixture");
    assert_eq!(collection.origin, Origin::Inferred);
    assert!(
        matches!(&collection.initial,Some(Expr::Literal{value}) if value["data"][1]["badge"]=="Pine")
    );
    for name in ["remote", "shadow", "guarded", "spread", "disabled"] {
        let slot = slots
            .iter()
            .find(|s| s.name == name)
            .expect("external query");
        assert!(
            !matches!(slot.initial, Some(Expr::Literal { .. })),
            "{name} must remain unknown"
        );
    }
    assert_eq!(
        model
            .diagnostics
            .iter()
            .filter(|d| d.code == "static-query-sample")
            .count(),
        1
    );
}

#[test]
fn resource_queries_use_only_the_reachable_literal_or_generated_fixture() {
    let project = tempfile::tempdir().expect("fixture");
    fs::write(project.path().join("App.tsx"),r#"
import {useQuery} from "@tanstack/react-query";
function makeFixtures() {
 const stock=[];
 for (let i=0;i<5;i++) stock.push({code:`X-${i}`,category:"hardware",source:unknownCall()});
 return {stock};
}
const registry=makeFixtures();
function windowRows(items){return { entries: items.slice(0,4), count: items.length };}
function service(opts){return {find(key){return windowRows(opts.inventory[key])},wrong(key){return windowRows(opts.inventory["labels"])}};}
export const client=service({inventory:{parts:registry.stock,labels:[{name:"From fixture"}]}});
export function useShelf(resource){return useQuery({queryKey:["list",resource],queryFn:()=>client.find(resource)});}
function useOther(resource){return useQuery({queryKey:["list",resource],queryFn:()=>client.wrong(resource)});}
export default function App(){
 const wrong=useOther("parts");
 const parts=useShelf("parts");
 const labels=useShelf("labels");
 const unknown=useShelf("unknown");
 const exportRows=()=>client.find("parts");
 return <div>{parts.data}</div>
}
"#).expect("source");
    let model = extract(project.path(), Path::new("App.tsx")).expect("model");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let parts = app.slots.iter().find(|s| s.name == "parts").expect("parts");
    assert!(
        matches!(&parts.initial,Some(Expr::Literal{value}) if value["data"]["entries"][0]["category"]=="hardware" && value["data"]["entries"][0].get("source").is_none())
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "static-query-sample" && d.message.contains("synthetic"))
    );
    let labels = app
        .slots
        .iter()
        .find(|s| s.name == "labels")
        .expect("labels");
    assert!(
        matches!(&labels.initial,Some(Expr::Literal{value}) if value["data"]["entries"][0]["name"]=="From fixture")
    );
    assert!(!matches!(
        app.slots
            .iter()
            .find(|s| s.name == "wrong")
            .expect("wrong key")
            .initial,
        Some(Expr::Literal { .. })
    ));
    assert!(!matches!(
        app.slots
            .iter()
            .find(|s| s.name == "unknown")
            .expect("unknown")
            .initial,
        Some(Expr::Literal { .. })
    ));
}
