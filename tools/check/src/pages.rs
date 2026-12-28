//! Match the demo's own project against the published HTML, independently of its model.
use crate::Result;
use serde::Deserialize;
use std::{collections::BTreeSet, fs, path::Path};

const DIALOG: &str = "/examples.html#overlay:manifest-dialog";
const PAGES: [&str; 5] = [
    "/",
    "/architecture.html",
    "/cli.html",
    "/examples.html",
    "/showcase.html",
];

fn inventory(files: impl IntoIterator<Item = String>) -> Result<BTreeSet<String>> {
    let mut routes = BTreeSet::new();
    for file in files {
        if file == "index.html" {
            routes.insert("/".to_owned());
        } else if file.ends_with(".html") {
            routes.insert(format!("/{file}"));
        }
    }
    for route in PAGES {
        if !routes.contains(route) {
            return Err(format!("missing staged page {route}").into());
        }
    }
    routes.insert(DIALOG.into());
    Ok(routes)
}

#[derive(Deserialize)]
struct Model {
    screens: Vec<Screen>,
}

#[derive(Deserialize)]
struct Screen {
    route: String,
}

fn compare(routes: &BTreeSet<String>, model: Model) -> Result {
    let mut missing = routes.clone();
    for screen in model.screens {
        if !missing.remove(&screen.route) {
            return Err(format!("unexpected or repeated route {}", screen.route).into());
        }
    }
    if !missing.is_empty() {
        return Err(format!("missing site routes {missing:?}").into());
    }
    Ok(())
}

pub(super) fn check(site: &Path) -> Result {
    let mut files = Vec::new();
    for entry in fs::read_dir(site)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            files.push(
                entry
                    .file_name()
                    .into_string()
                    .map_err(|_| "invalid site filename")?,
            );
        }
    }
    let routes = inventory(files)?;
    for name in [
        "source-model.json",
        "expanded-model.json",
        "expanded-model-1440x920.json",
    ] {
        let path = site.join("demo/archive/dui-site").join(name);
        let model = serde_json::from_slice(&fs::read(&path)?)?;
        compare(&routes, model).map_err(|error| format!("{} {error}", path.display()))?;
    }
    println!("{}", routes.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILES: [&str; 6] = [
        "index.html",
        "architecture.html",
        "cli.html",
        "examples.html",
        "showcase.html",
        "site.js",
    ];

    fn model(routes: &BTreeSet<String>) -> Model {
        Model {
            screens: routes
                .iter()
                .cloned()
                .map(|route| Screen { route })
                .collect(),
        }
    }

    #[test]
    fn covers_every_staged_html_file_and_the_dialog() -> Result {
        let routes = inventory(FILES.into_iter().chain(["another.html"]).map(String::from))?;
        assert_eq!(routes.len(), 7);
        assert!(routes.contains("/another.html") && routes.contains(DIALOG));
        let mut full = model(&routes);
        full.screens.reverse();
        compare(&routes, full)?;
        assert!(inventory(FILES[1..].iter().copied().map(String::from)).is_err());
        Ok(())
    }

    #[test]
    fn rejects_missing_extra_and_substituted_routes_even_when_totals_match() -> Result {
        let routes = inventory(FILES.map(String::from))?;
        let mut wrong = model(&routes);
        wrong.screens.retain(|screen| screen.route != DIALOG);
        assert!(compare(&routes, wrong).is_err());
        for route in ["/", "/unrelated.html"] {
            let mut altered = model(&routes);
            altered.screens[1].route = route.into();
            assert!(compare(&routes, altered).is_err());
        }
        let mut extra = model(&routes);
        extra.screens.push(Screen {
            route: "/unrelated.html".into(),
        });
        assert!(compare(&routes, extra).is_err());
        Ok(())
    }
}
