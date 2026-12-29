//! Expo Router: the routes that files under the app directory declare, and how a link finds one.
use super::{
    super::edges::ScreenRef,
    files::relative,
    modules::{Graph, Module},
    report::{Entry, Report},
    text::{before_query, extension, group_array, is_catch_all, is_group, is_parameter},
    tree::{Field, Kind, NodeId, Tree},
    values::{Goal, Segment},
};
use std::{collections::BTreeMap, rc::Rc};

/// The files of one route by platform, with `base` for the file without a platform suffix.
#[derive(Default)]
struct Variants<'a> {
    base: Option<&'a str>,
    native_only: bool,
}

/// The route files by key, in the order in which the keys first appear.
fn routes<'a>(app: &str, files: &'a [String]) -> Vec<(String, Variants<'a>)> {
    let mut order: BTreeMap<String, usize> = BTreeMap::new();
    let mut routes: Vec<(String, Variants<'a>)> = Vec::new();
    for file in files {
        let path = relative(app, file);
        let stem = &path[..path.len() - extension(path).len()];
        let platform = stem
            .rsplit_once('.')
            .filter(|(_, word)| ["android", "ios", "native", "web"].contains(word));
        let route = platform.map_or(stem, |(route, _)| route);
        let leaf = route.rsplit('/').next().unwrap_or_default();
        let is_special = leaf.starts_with('+') && leaf != "+not-found";
        if leaf == "_layout" || leaf.ends_with("+api") || is_special {
            continue;
        }
        let at = *order.entry(route.to_owned()).or_insert_with(|| {
            routes.push((route.to_owned(), Variants::default()));
            routes.len() - 1
        });
        let variants = &mut routes[at].1;
        match platform {
            None => variants.base = Some(file),
            Some((_, word)) => variants.native_only |= word != "web",
        }
    }
    routes
}

fn default_export(module: &Module) -> Option<NodeId> {
    let tree = &module.tree;
    tree.many(Tree::ROOT, Field::Statements)
        .iter()
        .copied()
        .find(|statement| {
            let kind = tree.kind(*statement);
            if kind == Kind::FunctionDeclaration || kind == Kind::ClassDeclaration {
                return module.has_modifier(*statement, Kind::DefaultKeyword);
            }
            if kind == Kind::ExportAssignment {
                return !tree.is_export_equals(*statement);
            }
            kind == Kind::ExportDeclaration
                && !tree.is_type_only(*statement)
                && tree
                    .one(*statement, Field::ExportClause)
                    .is_some_and(|clause| {
                        tree.many(clause, Field::Elements).iter().any(|element| {
                            !tree.is_type_only(*element) && tree.name(*element) == Some("default")
                        })
                    })
        })
}

/// The names of a route, one for each group of an array segment, and its URL path.
fn names_and_path(route: &str) -> (Vec<String>, String) {
    let mut parts: Vec<&str> = route.split('/').collect();
    if parts.last() == Some(&"index") {
        parts.pop();
    }
    let mut names = vec![String::new()];
    for part in &parts {
        let segments = group_array(part).unwrap_or_else(|| vec![(*part).to_owned()]);
        names = names
            .iter()
            .flat_map(|prefix| {
                segments
                    .iter()
                    .map(move |segment| format!("{prefix}/{segment}"))
            })
            .collect();
    }
    parts.retain(|part| !is_group(part));
    (names, format!("/{}", parts.join("/")))
}

pub(super) fn discover(
    root: &str,
    app: &str,
    files: &[String],
    graph: &Graph,
    report: &mut Report,
) {
    for (route, variants) in routes(app, files) {
        let Some(base) = variants.base else {
            if variants.native_only {
                graph.warn(format!(
                    "Expo Router requires a non-platform route file for {route}"
                ));
            }
            continue;
        };
        let module: Option<Rc<Module>> = graph.module(base);
        let declared = module.and_then(|module| {
            let node = default_export(&module)?;
            Some((module, node))
        });
        let Some((module, node)) = declared else {
            graph.warn(format!(
                "No parseable default screen export in {}",
                relative(root, base)
            ));
            continue;
        };
        let (names, path) = names_and_path(&route);
        let shown = graph.export_decl(&module, "default");
        for name in names {
            let screen = ScreenRef {
                path: path.clone(),
                name: if name.is_empty() {
                    "/".to_owned()
                } else {
                    name
                },
                source: module.source.clone(),
                line: Some(module.tree.line(node)),
            };
            report.screen(screen, None, path.contains('['), shown.clone(), None);
        }
    }
}

/// The absolute route path that a link means on the screen at `current`.
fn normalize(raw: &str, current: &str) -> Option<String> {
    let clean = before_query(raw);
    if clean.is_empty() {
        return Some("/".to_owned());
    }
    let mut parts: Vec<&str> = Vec::new();
    let is_relative = clean.starts_with("./") || clean.starts_with("../");
    if is_relative {
        parts.extend(
            current
                .split('/')
                .filter(|part| !part.is_empty() && !is_group(part)),
        );
        parts.pop();
    } else if !clean.starts_with('/') {
        return None;
    }
    for part in clean.split('/').filter(|part| !part.is_empty()) {
        match part {
            "." if is_relative => {}
            ".." if is_relative => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

fn segments(path: &str) -> Vec<&str> {
    path.split('/').filter(|part| !part.is_empty()).collect()
}

/// Whether each segment of the route accepts the segment of the target at its place.
fn accepts<T>(route: &str, target: &[T], accept: impl Fn(&str, &T) -> bool) -> bool {
    let route = segments(route);
    route.len() == target.len()
        && route
            .iter()
            .zip(target)
            .all(|(part, target)| !is_catch_all(part) && accept(part, target))
}

fn pick(entries: &[Entry], matches: impl Fn(&ScreenRef) -> bool) -> Vec<&ScreenRef> {
    entries
        .iter()
        .map(|entry| &entry.screen)
        .filter(|screen| matches(screen))
        .collect()
}

/// The screens that a target can open. An exact name wins over an exact path, and both win over
/// a route with parameters.
pub(super) fn matching<'a>(goal: &Goal, entries: &'a [Entry], current: &str) -> Vec<&'a ScreenRef> {
    match goal {
        Goal::Dynamic(_) | Goal::External => Vec::new(),
        Goal::Exact(raw) => {
            let Some(path) = normalize(raw, current) else {
                return Vec::new();
            };
            let mut found = pick(entries, |screen| screen.name == path);
            if found.is_empty() {
                found = pick(entries, |screen| screen.path == path);
            }
            if found.is_empty() {
                let target = segments(&path);
                found = pick(entries, |screen| {
                    accepts(&screen.path, &target, |part, target| {
                        is_parameter(part) || part == *target
                    })
                });
            }
            found
        }
        Goal::Pattern(_, target) => pick(entries, |screen| {
            accepts(&screen.path, target, |part, target| match target {
                Segment::Dynamic => is_parameter(part),
                Segment::Text(text) => part == text,
            })
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_links_start_at_the_parent_of_the_screen() {
        assert_eq!(normalize("./b?x=1", "/a/c").as_deref(), Some("/a/b"));
        assert_eq!(normalize("../../b", "/a/c").as_deref(), Some("/b"));
        assert_eq!(normalize("/a//./b/", "/").as_deref(), Some("/a/./b"));
        assert_eq!(normalize("#top", "/a").as_deref(), Some("/"));
        assert_eq!(normalize("b", "/a"), None);
    }

    #[test]
    fn array_groups_name_one_route_each() {
        let (names, path) = names_and_path("(home,search)/user/index");
        assert_eq!(names, ["/(home)/user", "/(search)/user"]);
        assert_eq!(path, "/user");
        assert_eq!(names_and_path("index"), (vec![String::new()], "/".into()));
    }
}
