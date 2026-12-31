use super::super::{
    list,
    model::{self, Choice},
};
use crate::Result;
use serde_json::{Value, json};

const NONE: Value = Value::Null;

#[test]
fn reviewed_routes_survive_missing_or_unrelated_captures() -> Result {
    let screens =
        ["/", "/other", "/article"].map(|route| json!({"id":format!("id:{route}"),"route":route}));
    let select = |screens: &[Value], routes: &[&str], cells: &[Value]| {
        let routes: Vec<_> = routes.iter().map(|route| (*route).to_owned()).collect();
        model::select(
            screens,
            &Choice {
                limit: 2,
                routes: Some(&routes),
                start: "/",
                cells,
                hints: &NONE,
            },
        )
    };
    for cells in [&[][..], &[json!({"path":"/other"})]] {
        assert_eq!(
            select(&screens, &["/", "/article"], cells)?,
            ["id:/", "id:/article"]
        );
    }
    for routes in [&["/", "/gone"][..], &["/", "/"], &["/"]] {
        assert!(select(&screens, routes, &[]).is_err(), "{routes:?}");
    }
    let mut twice = screens.to_vec();
    twice.push(screens[0].clone());
    assert!(select(&twice, &["/", "/article"], &[]).is_err());
    Ok(())
}

#[test]
fn navigation_hints_only_fill_the_places_that_captures_leave() -> Result {
    let routes = ["/", "/a", "/b", "/c", "/d"];
    let screens = routes.map(|route| json!({"id":route,"route":route}));
    let cells = routes.map(|path| json!({"path":path}));
    let hints = json!({"/":{},"/a":{},"/b":{}});
    let select = |limit: usize, start: &str| {
        model::select(
            &screens,
            &Choice {
                limit,
                routes: None,
                start,
                cells: &cells,
                hints: &hints,
            },
        )
    };
    assert_eq!(select(3, "/")?, ["/", "/c", "/d"]);
    assert_eq!(select(4, "/")?, ["/", "/c", "/d", "/a"]);
    assert_eq!(select(2, "/b")?, ["/b", "/"]);
    Ok(())
}

#[test]
fn pruning_retains_instances_layouts_global_and_unknown_owners() -> Result {
    let mut model = json!({"screens":[{"id":"home","component":"page","layoutChain":["layout"]},{"id":"login","component":"auth"}],"components":[{"id":"page","root":{"kind":"instance","id":"child","component":"button"}},{"id":"button"},{"id":"layout"},{"id":"auth"}],"documentStyle":{"displayClasses":{"*":[1],"page":[2],"layout":[3],"button":[4],"auth":[5],"unknown":[6]},"styleEvidence":[{"screen":"home"},{"screen":"login"},{"screen":"unknown"}]},"edges":[{"from":"child","to":{"kind":"screen","screen":"login"}},{"from":"child","to":{"kind":"screen","screen":"home"}}],"motion":[{"target":"child"},{"target":"gone"}]});
    let kept = model::prune(model.clone(), &["home".into()])?;
    assert_eq!(
        kept["documentStyle"],
        json!({"displayClasses":{"*":[1],"page":[2],"layout":[3],"button":[4],"unknown":[6]},"styleEvidence":[{"screen":"home"},{"screen":"unknown"}]})
    );
    assert_eq!(kept["edges"], json!([model["edges"][1]]));
    assert_eq!(kept["motion"], json!([model["motion"][0]]));
    model["documentStyle"] = json!({"displayClasses":{"auth":[5]}});
    assert!(
        model::prune(model, &["home".into()])?
            .get("documentStyle")
            .is_none()
    );
    Ok(())
}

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
