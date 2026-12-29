use super::super::{archive, export, list, model, projection};
use crate::Result;
use serde_json::{Value, json};
use std::fs;

fn fixture_graph() -> Value {
    let nodes = [("home", "/"), ("blog", "/blog/"), ("other", "/other")]
        .map(|(id, label)| json!({"id":id,"kind":"screen","label":label}));
    let overview = nodes
        .iter()
        .map(|n| json!({"path":n["label"],"width":390,"status":"unverified"}))
        .collect::<Vec<_>>();
    json!({"nodes":nodes,"overview":overview,"edges":[{"kind":"linksTo","source":"home","target":"blog"},{"kind":"redirectsTo","from":"/old","target":"blog"},{"kind":"linksTo","source":"other","target":"home"},{"kind":"linksTo","source":"home","target":"other"},{"kind":"redirectsTo","from":"/gone","target":"other"}]})
}
#[test]
fn graph_pruning_preserves_exact_labels_and_validates_before_filtering() -> Result {
    let screens = [
        json!({"id":"home"}),
        json!({"id":"model-blog","route":"/blog"}),
    ];
    let base = fixture_graph();
    for details in [true, false] {
        let mut graph = base.clone();
        if details {
            graph["cells"] = graph["overview"].clone();
            for cell in graph["cells"].as_array_mut().ok_or("Expected cells")? {
                cell["width"] = 1440.into();
            }
        }
        model::prune_graph(&mut graph, &screens)?;
        assert_eq!(graph["edges"], json!([base["edges"][0], base["edges"][1]]));
        assert_eq!(graph.get("cells").is_some(), details);
        let decoded = crate::overview::decode(&graph)?;
        assert_eq!(list(&decoded, "screens").len(), 2);
        assert_eq!(decoded["screens"][0]["path"], "/");
        let blog = &decoded["screens"][1];
        assert_eq!(blog["path"], "/blog/");
        assert_eq!(blog["cells"][0]["width"], if details { 1440 } else { 390 });
        assert_eq!(
            blog["entries"][0]["width"],
            if details { json!(390) } else { Value::Null }
        );
        assert_eq!(blog["redirectedFrom"][0]["route"], "/old");
        assert_eq!(list(&decoded, "links").len(), 1);
    }
    for key in ["overview", "cells", "edges"] {
        let mut graph = base.clone();
        graph[key] = if key == "edges" {
            json!([{"kind":"linksTo","source":"other","target":"missing"}])
        } else {
            json!([{"path":"/blog","width":390,"status":"unverified"}])
        };
        assert!(model::prune_graph(&mut graph, &screens).is_err());
    }
    Ok(())
}

#[test]
fn descendants_with_a_second_owner_survive_pruning() -> Result {
    let mut base = fixture_graph();
    base["nodes"]
        .as_array_mut()
        .ok_or("Expected nodes")?
        .extend([
            json!({"kind":"state","id":"default"}),
            json!({"kind":"cell","id":"default/390"}),
        ]);
    base["edges"] = json!([{"kind":"rendersAt","source":"default","target":"default/390"},{"kind":"plans","source":"other","target":"default"}]);
    for shared in [false, true] {
        let mut graph = base.clone();
        if shared {
            graph["edges"]
                .as_array_mut()
                .ok_or("Expected edges")?
                .push(json!({"kind":"plans","source":"home","target":"default"}));
        }
        model::prune_graph(&mut graph, &[json!({"id":"home"}), json!({"id":"blog"})])?;
        assert_eq!(list(&graph, "nodes").len(), if shared { 4 } else { 2 });
        assert_eq!(list(&graph, "edges").len(), if shared { 2 } else { 0 });
        assert_eq!(list(&crate::overview::decode(&graph)?, "screens").len(), 2);
    }
    Ok(())
}

#[test]
fn export_keeps_only_public_observations_and_counts_drawn_cells() -> Result {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut graph = fixture_graph();
    graph["sourceInputs"] = "private.json".into();
    fs::write(root.join("graph.json"), graph.to_string())?;
    let tree = vec![json!({"tag":"div"}); 10];
    let cell = json!({"path":"/","width":390,"image":"card.png","locale":"en","status":"unverified","observation":{"renderTree":tree,"redirectedTo":"/","bootstrapJs":"hidden"}});
    let report = json!({"cells":[cell,cell],"locales":["en","ko"],"screenDiscovery":{"routeStates":{"rows":[]}}});
    fs::write(root.join("report.json"), report.to_string())?;
    fs::write(
        root.join("card.png"),
        b"\x89PNG\r\n\x1a\n00000000\0\0\x01\x86\0\0\x03\x4c",
    )?;
    let enriched = export::enrich(root)?;
    let cells = list(&enriched, "cells");
    assert_eq!(enriched["nodes"], graph["nodes"]);
    assert_eq!(enriched["edges"], graph["edges"]);
    assert_eq!(enriched["screenDiscovery"], report["screenDiscovery"]);
    assert_eq!(enriched["locales"], report["locales"]);
    assert!(enriched.get("sourceInputs").is_none());
    assert_eq!(cells[0]["imageWidth"], 390);
    assert_eq!(cells[0]["imageHeight"], 844);
    assert_eq!(cells[0]["renderTree"], json!(tree));
    assert_eq!(cells[0]["redirectedTo"], "/");
    projection::check(&enriched, &[])?;
    assert_eq!(archive::counts(&enriched, cells, "fixture")?, [2, 0, 0]);
    assert!(archive::counts(&enriched, &cells[..1], "fixture").is_err());
    Ok(())
}
