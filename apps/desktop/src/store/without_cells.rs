//! Owns the screens of a run that the map planned no cells for. The map stores a screen with its
//! cells, so only the archive of the run has them.
use super::{ScreenItem, old_names::is_name};
use dui_core::model::Screen;
use std::collections::BTreeSet;

/// Adds the screens that only the archive has, with the links from and to them.
pub(super) fn add_screens(screens: &mut Vec<ScreenItem>, archived: Vec<ScreenItem>) {
    // The archive has other names for these, so it cannot be told which of them are missing.
    if screens
        .iter()
        .any(|it| it.native_source.is_some() || is_name(&it.path))
    {
        return;
    }
    let stored: BTreeSet<String> = screens.iter().map(|it| it.path.clone()).collect();
    for mut screen in archived {
        if let Some(known) = screens.iter_mut().find(|it| it.path == screen.path) {
            let links = screen.outgoing.into_iter();
            known
                .outgoing
                .extend(links.filter(|link| !stored.contains(&link.to_path)));
        } else {
            screen.id = Screen::derive_id(&screen.path).as_str().to_owned();
            screens.push(screen);
        }
    }
    screens.sort_by(|a, b| a.path.cmp(&b.path));
}

#[cfg(test)]
mod tests {
    use crate::store::{load_workspace, old_names::tests::Store};
    use dui_core::model::Screen;
    use serde_json::json;
    use std::fs;

    const REST: &str = "/docs/*rest";

    #[test]
    fn a_dynamic_route_without_cells_is_listed_with_its_links() {
        let store = Store::new();
        store.run("saved", 1, &[("/about", "/about")]);
        let screen =
            |path: &str| json!({"kind": "screen", "id": format!("route:{path}"), "label": path});
        let link = |from: &str, to: &str| {
            json!({"kind": "linksTo", "origin": "syntax",
                "source": format!("route:{from}"), "target": format!("route:{to}")})
        };
        let graph = json!({
            "nodes": [screen("/"), screen("/about"), screen(REST)],
            "edges": [link("/", "/about"), link("/", REST), link(REST, "/about")],
        });
        let runs = store.home().join("projects").join(&store.project);
        let file = runs.join("runs/saved/graph.json");
        fs::write(file, graph.to_string()).expect("test fixture");

        let shown = load_workspace(store.home()).expect("workspace");
        let screens = &shown.runs[0].screens;
        let paths = screens.iter().map(|it| it.path.as_str());
        assert!(paths.eq(["/", "/about", REST]));
        assert_eq!(screens[2].id, Screen::derive_id(REST).as_str());
        assert!(screens[2].cells.is_empty());
        let links = |at: usize| screens[at].outgoing.iter().map(|it| it.to_path.as_str());
        assert!(links(0).eq(["/about", REST]), "each link once");
        assert!(links(2).eq(["/about"]));
    }
}
