//! The screens of an Astro project without a static build, from its page files alone. What the
//! pages show comes later: from the running server, or from a build.

use super::{
    pages::{PAGE_EXTENSIONS, pattern_from_stem, without_extension},
    settings,
    static_build::{digest, empty_model, files_below, read, source_file},
};
use dui_core::source_model::{
    Component, Diagnostic, Extractor, Location, Node, Origin, Placeholder, Screen, SourceModel,
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

pub(crate) const EXTRACTOR: &str = "dui-astro-source";
/// A page whose addresses only the code of the project knows.
const ADDRESSES_UNREAD: &str = "route-addresses-unread";
const WAITS: &str = "No build and no server";
const WAITS_REASON: &str = "This page needs a build or a running server.\nBuild the project and run `dui map` again,\nor open the map with `--server` and the\naddress of the development server.";
/// The same for a page with addresses that a server does not tell.
const ADDRESSES_REASON: &str =
    "Its addresses are not known without a build.\nBuild the project and run `dui map` again.";

/// What a saved map keeps of this kind of extraction for the next one.
pub(super) fn state() -> Value {
    json!({"version": 1, "from": "pages"})
}

pub(super) fn is_state(state: &Value) -> bool {
    state["from"] == "pages"
}

fn page_stem(file: &str) -> Option<&str> {
    without_extension(file, &PAGE_EXTENSIONS).or_else(|| without_extension(file, &["html"]))
}

/// Whether the file is a page. Names that begin with an underscore are none, nor are endpoints.
fn is_page(file: &str) -> bool {
    let below = file.strip_prefix("src/pages/").unwrap_or(file);
    !below.split('/').any(|part| part.starts_with('_')) && page_stem(file).is_some()
}

fn page_files(root: &Path) -> Result<Vec<String>, String> {
    let mut files = files_below(root, "src/pages", |_| true)?;
    files.retain(|file| is_page(file));
    Ok(files)
}

/// The route of a page file, and whether it has a parameter.
fn route(file: &str) -> (String, bool) {
    let pattern = pattern_from_stem(page_stem(file).unwrap_or(file));
    let mut has_parameter = false;
    let parts = pattern.split('/').map(|part| {
        has_parameter |= part.contains('[');
        let name = part
            .strip_prefix('[')
            .and_then(|part| part.strip_suffix(']'));
        match name.filter(|name| !name.contains(['[', ']'])) {
            Some(name) => match name.strip_prefix("...") {
                Some(rest) => format!("*{rest}"),
                None => format!(":{name}"),
            },
            None => part.to_owned(),
        }
    });
    let route = parts.collect::<Vec<_>>().join("/");
    (route, has_parameter)
}

/// Whether a build makes this page: one with a fixed address that is not left to the server.
fn is_built(file: &str, text: &str) -> bool {
    !route(file).1 && !text.contains("export const prerender = false")
}

/// Whether the build in `dist/` has every page that it makes. `astro build` empties the folder
/// first and writes one page after the other.
pub(super) fn is_build_complete(root: &Path) -> bool {
    let Ok(files) = page_files(root) else {
        return false;
    };
    root.join("dist").is_dir()
        && files.iter().all(|file| {
            let Ok(text) = read(&root.join(file)) else {
                return false;
            };
            let route = route(file).0;
            let name = route.trim_start_matches('/');
            !is_built(file, &String::from_utf8_lossy(&text))
                || root.join("dist").join(name).join("index.html").is_file()
                || root.join("dist").join(format!("{name}.html")).is_file()
        })
}

pub(super) fn extract(root: &Path) -> Result<SourceModel, String> {
    let extractor = Extractor {
        name: EXTRACTOR.to_owned(),
        version: "0.1.0".to_owned(),
    };
    let mut model = empty_model(extractor);
    let mut seen = BTreeSet::new();
    for file in page_files(root)? {
        let bytes = read(&root.join(&file))?;
        let (route, has_parameter) = route(&file);
        let location = Location {
            file: file.clone(),
            line: 1,
            column: 1,
            start: 0,
            end: 0,
        };
        let diagnostic = |code: &str, message: String| Diagnostic {
            code: code.to_owned(),
            message,
            location: Some(location.clone()),
        };
        if !seen.insert(route.clone()) {
            let message = format!("{file}: another page file has the route {route}");
            model
                .diagnostics
                .push(diagnostic("duplicate-route", message));
            continue;
        }
        let is_unread = has_parameter && String::from_utf8_lossy(&bytes).contains("getStaticPaths");
        if is_unread {
            let message = "Addresses not known: getStaticPaths names them, and dui does not run the code of the project. A build has them";
            model
                .diagnostics
                .push(diagnostic(ADDRESSES_UNREAD, message.to_owned()));
        }
        let component = format!("astro:{route}");
        model.files.push(source_file(&file, digest(&bytes)));
        model.components.push(Component {
            id: component.clone(),
            name: route.clone(),
            location: location.clone(),
            slots: Vec::new(),
            root: Node::Placeholder(Placeholder {
                id: format!("{component}@0"),
                reason: if is_unread {
                    ADDRESSES_REASON
                } else {
                    WAITS_REASON
                }
                .to_owned(),
                subject: Some(WAITS.to_owned()),
                location: location.clone(),
            }),
        });
        model.screens.push(Screen {
            id: format!("route:{route}"),
            name: route.clone(),
            // A rest parameter in an Astro page can consume zero segments. Keep
            // the screen id stable and express this in the matching pattern.
            route_template: has_parameter.then(|| {
                if is_unread
                    && route
                        .rsplit('/')
                        .next()
                        .is_some_and(|part| part.starts_with('*'))
                {
                    format!("{route}?")
                } else {
                    route.clone()
                }
            }),
            route: (!has_parameter).then_some(route),
            component,
            layout_chain: Vec::new(),
            ends_at: None,
            shown_state: None,
            departures: Vec::new(),
            origin: Origin::Syntax,
            location,
        });
    }
    if model.screens.is_empty() {
        return Err(settings::no_pages(root));
    }
    model.files.sort_by(|a, b| a.path.cmp(&b.path));
    model.components.sort_by(|a, b| a.id.cmp(&b.id));
    model.screens.sort_by(|a, b| a.id.cmp(&b.id));
    let (config, unread) = settings::unread(root);
    if !unread.is_empty() {
        model.diagnostics.push(Diagnostic {
            code: settings::UNREAD.to_owned(),
            message: format!("{config}: {}", unread.join(", ")),
            location: None,
        });
    }
    Ok(model)
}

/// Why nobody can say at which address the running server has `screen`.
pub(crate) fn unread_addresses<'a>(model: &'a SourceModel, screen: &Screen) -> Option<&'a str> {
    let of_page = |diagnostic: &&Diagnostic| {
        diagnostic.code == ADDRESSES_UNREAD
            && (diagnostic.location.as_ref()).is_some_and(|at| at.file == screen.location.file)
    };
    let found = model.diagnostics.iter().find(of_page)?;
    screen.route_template.as_ref()?;
    Some(&found.message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_file_has_the_route_that_astro_gives_it() {
        let cases = [
            ("src/pages/index.astro", "/", false),
            ("src/pages/about.md", "/about", false),
            ("src/pages/old.html", "/old", false),
            ("src/pages/docs/index.mdx", "/docs", false),
            ("src/pages/tags/[tag].astro", "/tags/:tag", true),
            (
                "src/pages/tags/[tag]/[...page].astro",
                "/tags/:tag/*page",
                true,
            ),
            ("src/pages/[...blog]/index.astro", "/*blog", true),
            ("src/pages/[lang]-[v]/a.astro", "/[lang]-[v]/a", true),
        ];
        for (file, expected, has_parameter) in cases {
            assert_eq!(route(file), (expected.to_owned(), has_parameter), "{file}");
        }
    }

    #[test]
    fn endpoints_and_names_with_an_underscore_are_no_pages() {
        let cases = [
            ("src/pages/index.astro", true),
            ("src/pages/rss.xml.ts", false),
            ("src/pages/_draft.astro", false),
            ("src/pages/tags/_components/Card.astro", false),
        ];
        for (file, expected) in cases {
            assert_eq!(is_page(file), expected, "{file}");
        }
    }
}
