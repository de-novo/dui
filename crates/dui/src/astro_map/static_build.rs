//! Builds the route content model of an Astro static build and matches it with the page
//! sources. No application code, server or browser runs.
//!
//! The build is the baseline. A saved edit of one static text is applied to the built page
//! when the old text stands there exactly once. Any other edit hides the pages it can change
//! until the project is built again.

use super::{
    built_page::{self, PageLink},
    pages::{
        PAGE_EXTENSIONS, Pages, affected_routes, built_route, has_extension, linked_route,
        sorted_unique,
    },
    template::static_texts,
    text::{Decoded, escape_html, order},
};
use dui_core::source_model::{
    Component, Diagnostic, Edge, EdgeKind, EdgeTarget, Extractor, Language, Location, Origin,
    Screen, SourceFile, SourceModel,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

/// What one source file was when the site was built.
#[derive(Clone, Serialize, Deserialize)]
struct Snapshot {
    sha256: String,
    texts: Vec<String>,
}

/// The baseline kept between extractions: the build and the sources it came from.
#[derive(Serialize, Deserialize)]
struct SourceState {
    version: u32,
    build: BTreeMap<String, String>,
    files: BTreeMap<String, Snapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reuse: Option<Reuse>,
}

#[derive(Serialize, Deserialize)]
struct Reuse {
    /// Whether every route showed its built content, so the others can be kept.
    clean: bool,
    routes: Vec<KeptRoute>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeptRoute {
    route: String,
    html: String,
    source: String,
    edge_count: usize,
}

/// Reads a saved state. One that is damaged or of another version is no baseline.
fn read_state(value: &Value) -> Option<SourceState> {
    if value["version"] != 1 {
        return None;
    }
    Some(SourceState {
        version: 1,
        build: Deserialize::deserialize(&value["build"]).ok()?,
        files: Deserialize::deserialize(&value["files"]).ok()?,
        reuse: Deserialize::deserialize(&value["reuse"]).ok(),
    })
}

struct Current {
    sha256: String,
    texts: Vec<Decoded>,
}

impl Current {
    fn read(path: &Path) -> Result<Self, String> {
        let bytes = read(path)?;
        Ok(Self {
            sha256: digest(&bytes),
            texts: static_texts(&String::from_utf8_lossy(&bytes))?,
        })
    }

    fn snapshot(&self, file: &str) -> Result<Snapshot, String> {
        let texts = self.texts.iter().cloned().collect::<Result<_, _>>();
        Ok(Snapshot {
            sha256: self.sha256.clone(),
            texts: texts.map_err(|_| {
                format!("{file}: a character reference is half of a surrogate pair")
            })?,
        })
    }
}

/// One static text that differs from the build.
struct TextPatch {
    file: String,
    before: String,
    after: Decoded,
    routes: Option<Vec<String>>,
}

/// An edit whose effect on the build is not known.
struct Gap {
    file: String,
    routes: Option<Vec<String>>,
    reason: &'static str,
}

enum Edit {
    Text(TextPatch),
    Unknown(Gap),
}

struct PatchedPage {
    html: String,
    /// Why an edited text cannot stand on the page. A hidden page does not need it.
    unreadable: Option<String>,
}

struct Row {
    /// Project-relative path of the built page.
    html: String,
    route: String,
}

struct Built {
    component: Component,
    screen: Screen,
    edges: Vec<Edge>,
    source: String,
    /// Same-site targets of the page, sorted.
    links: Vec<String>,
}

pub(super) struct Whole {
    pub(super) model: SourceModel,
    pub(super) routes: Vec<Value>,
    pub(super) source_state: Value,
}

pub(super) struct Page {
    pub(super) component: Component,
    pub(super) screen: Screen,
    pub(super) edges: Vec<Edge>,
    pub(super) source: SourceFile,
    pub(super) parsed: Vec<String>,
}

pub(super) enum Extracted {
    Whole(Box<Whole>),
    /// Nothing the model shows changed.
    Unchanged,
    /// One page changed. The state it was compared with stays the baseline.
    Page(Box<Page>),
}

pub(super) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// Files below `dir` with one of the extensions, relative to `root` and sorted. Hidden entries,
/// `node_modules` and symbolic links are left out.
pub(super) fn files_below(
    root: &Path,
    dir: &str,
    wanted: impl Fn(&str) -> bool,
) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(dir) = pending.pop() {
        let path = root.join(&dir);
        let failed = |error: std::io::Error| format!("{}: {error}", path.display());
        for entry in fs::read_dir(&path).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || name == "node_modules" {
                continue;
            }
            let kind = entry.file_type().map_err(failed)?;
            if kind.is_dir() {
                pending.push(format!("{dir}/{name}"));
            } else if kind.is_file() && wanted(&name) {
                out.push(format!("{dir}/{name}"));
            }
        }
    }
    out.sort_by(|a, b| order(a, b));
    Ok(out)
}

fn is_source(name: &str) -> bool {
    has_extension(name, &PAGE_EXTENSIONS)
}

/// The built text or its escaped form, when exactly one of the two decides the place.
/// `Err` carries how often the more frequent form occurs.
fn place_of(html: &str, text: &str) -> Result<String, usize> {
    let mut chosen = (text.to_owned(), html.matches(text).count());
    let escaped = escape_html(text);
    let count = html.matches(&escaped).count();
    if count > chosen.1 {
        chosen = (escaped, count);
    }
    if chosen.1 == 1 {
        Ok(chosen.0)
    } else {
        Err(chosen.1)
    }
}

fn patched(html: &str, place: &str, patch: &TextPatch) -> Result<String, String> {
    let after = patch.after.as_ref().map_err(|_| {
        format!(
            "{}: a character reference is half of a surrogate pair",
            patch.file
        )
    })?;
    Ok(html.replacen(place, &escape_html(after), 1))
}

fn compare(file: &str, before: &Snapshot, now: &Current, routes: &[String]) -> Option<Edit> {
    if before.sha256 == now.sha256 {
        return None;
    }
    let routes = affected_routes(file, routes);
    let unknown = |routes, reason| {
        Some(Edit::Unknown(Gap {
            file: file.to_owned(),
            routes,
            reason,
        }))
    };
    if !file.ends_with(".astro") {
        return unknown(
            routes,
            "Markdown content invalidation requires exact static text correlation and is not yet exact for this edit",
        );
    }
    if before.texts.len() != now.texts.len() {
        return unknown(
            routes,
            "the edit changes the static Astro template text structure",
        );
    }
    let mut changed = before
        .texts
        .iter()
        .zip(&now.texts)
        .filter(|(before, now)| now.as_ref() != Ok(before));
    let Some((before, after)) = changed.next() else {
        return unknown(
            routes,
            "the edit changes frontmatter, expressions or attributes rather than static template text",
        );
    };
    if changed.next().is_some() {
        return unknown(
            routes,
            "the edit changes multiple static Astro template text nodes",
        );
    }
    Some(Edit::Text(TextPatch {
        file: file.to_owned(),
        before: before.clone(),
        after: after.clone(),
        routes,
    }))
}

/// The edits since the baseline: texts to patch and what cannot be patched.
#[derive(Default)]
struct Edits {
    texts: Vec<TextPatch>,
    gaps: Vec<Gap>,
}

struct Site<'a> {
    root: &'a Path,
    build: BTreeMap<String, String>,
    rows: Vec<Row>,
    routes: Vec<String>,
    route_set: BTreeSet<String>,
    pages: Pages,
}

impl<'a> Site<'a> {
    fn open(root: &'a Path) -> Result<Self, String> {
        if !root.join("dist").is_dir() {
            return Err(
                "Astro static build is missing: dist/ (run the project's build first)".to_owned(),
            );
        }
        let html = files_below(root, "dist", |name| name.ends_with(".html"))?;
        let pages = if root.join("src/pages").is_dir() {
            files_below(root, "src/pages", is_source)?
        } else {
            Vec::new()
        };
        let mut build = BTreeMap::new();
        let mut rows = Vec::new();
        for html in html {
            build.insert(html.clone(), digest(&read(&root.join(&html))?));
            if let Some(route) = html.strip_prefix("dist/").and_then(built_route) {
                rows.push(Row { html, route });
            }
        }
        rows.sort_by(|a, b| order(&a.route, &b.route));
        let routes = sorted_unique(rows.iter().map(|row| row.route.clone()).collect());
        Ok(Self {
            root,
            build,
            rows,
            route_set: routes.iter().cloned().collect(),
            routes,
            pages: Pages::new(pages),
        })
    }

    fn source_of<'s>(&'s self, row: &'s Row) -> &'s str {
        self.pages.source(&row.route).unwrap_or(&row.html)
    }

    fn html(&self, row: &Row) -> Result<String, String> {
        let bytes = read(&self.root.join(&row.html))?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// The sources in path order.
    fn sources(&self) -> Result<Vec<(String, Current)>, String> {
        if !self.root.join("src").is_dir() {
            return Ok(Vec::new());
        }
        files_below(self.root, "src", is_source)?
            .into_iter()
            .map(|file| {
                let current = Current::read(&self.root.join(&file))?;
                Ok((file, current))
            })
            .collect()
    }

    fn build_page(
        &self,
        row: &Row,
        html: &str,
        edges_before: usize,
        stale: bool,
    ) -> Result<Built, String> {
        let source = self.source_of(row).to_owned();
        let component = format!("astro:{}", row.route);
        let location = Location {
            file: source.clone(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let (children, links) = if stale {
            let text = built_page::text_node(
                format!("{component}@stale.0"),
                "Astro source changed; exact static invalidation is unavailable for this edit. The stale static-build content is intentionally hidden.".to_owned(),
                location.clone(),
            );
            let notice = built_page::element(
                format!("{component}@stale"),
                "main",
                BTreeMap::new(),
                vec![text],
                location.clone(),
            );
            (vec![notice], Vec::new())
        } else {
            built_page::read(html, &row.html, &component)?
        };
        let edges = self.edges(links, edges_before);
        let links = edges.iter().map(|(_, target)| target.clone()).collect();
        let name = row.route.rsplit('/').next().filter(|name| !name.is_empty());
        Ok(Built {
            screen: Screen {
                id: format!("route:{}", row.route),
                name: row.route.clone(),
                route: Some(row.route.clone()),
                route_template: None,
                component: component.clone(),
                layout_chain: Vec::new(),
                ends_at: None,
                shown_state: None,
                departures: Vec::new(),
                origin: Origin::Syntax,
                location: location.clone(),
            },
            component: Component {
                root: built_page::root(&component, &row.html, html, children),
                id: component,
                name: name.unwrap_or("index").to_owned(),
                location,
                slots: Vec::new(),
            },
            edges: edges.into_iter().map(|(edge, _)| edge).collect(),
            source,
            links: sorted_unique(links),
        })
    }

    /// The edges of the same-site links, each with the route it names.
    fn edges(&self, links: Vec<PageLink>, before: usize) -> Vec<(Edge, String)> {
        links
            .into_iter()
            .filter_map(|link| linked_route(&link.href).map(|target| (link, target)))
            .enumerate()
            .map(|(position, (link, target))| {
                let to = if self.route_set.contains(&target) {
                    EdgeTarget::Screen {
                        screen: format!("route:{target}"),
                    }
                } else {
                    EdgeTarget::Route {
                        route: target.clone(),
                    }
                };
                let edge = Edge {
                    id: format!("edge:{}", before + position + 1),
                    from: link.node,
                    kind: EdgeKind::Link,
                    to,
                    address: None,
                    origin: Origin::Syntax,
                    location: link.location,
                };
                (edge, target)
            })
            .collect()
    }

    fn edits(&self, sources: &[(String, Current)], baseline: &BTreeMap<String, Snapshot>) -> Edits {
        let mut edits = Edits::default();
        for (file, current) in sources {
            match baseline.get(file) {
                Some(before) => match compare(file, before, current, &self.routes) {
                    Some(Edit::Text(patch)) => edits.texts.push(patch),
                    Some(Edit::Unknown(gap)) => edits.gaps.push(gap),
                    None => {}
                },
                None if file.starts_with("src/pages/") => edits.gaps.push(Gap {
                    file: file.clone(),
                    routes: affected_routes(file, &self.routes),
                    reason: "the Astro source was added after the static build baseline",
                }),
                None => {}
            }
        }
        let present: BTreeSet<&str> = sources.iter().map(|(file, _)| file.as_str()).collect();
        for file in baseline.keys() {
            if file.starts_with("src/pages/") && !present.contains(file.as_str()) {
                edits.gaps.push(Gap {
                    file: file.clone(),
                    routes: affected_routes(file, &self.routes),
                    reason: "the Astro page source was removed after the static build baseline",
                });
            }
        }
        edits
    }

    /// Every page with the patches in it. A page without the exact place of a patch adds a gap.
    fn patched_pages(&self, edits: &mut Edits) -> Result<Vec<PatchedPage>, String> {
        let mut pages = Vec::with_capacity(self.rows.len());
        for row in &self.rows {
            let mut html = self.html(row)?;
            let mut unreadable = None;
            for patch in &edits.texts {
                if let Some(routes) = &patch.routes
                    && !routes.contains(&row.route)
                {
                    continue;
                }
                match place_of(&html, &patch.before) {
                    Ok(place) => match patched(&html, &place, patch) {
                        Ok(patched) => html = patched,
                        Err(error) => unreadable = Some(error),
                    },
                    Err(count) => edits.gaps.push(Gap {
                        file: patch.file.clone(),
                        routes: Some(vec![row.route.clone()]),
                        reason: if count == 0 {
                            "the baseline rendered text was not present in the unchanged static build output"
                        } else {
                            "the baseline rendered text is ambiguous in the unchanged static build output"
                        },
                    }),
                }
            }
            pages.push(PatchedPage { html, unreadable });
        }
        Ok(pages)
    }

    fn whole(
        &self,
        prior: Option<SourceState>,
        sources: Vec<(String, Current)>,
    ) -> Result<Whole, String> {
        let baseline = match prior {
            Some(state) if state.build == self.build => state.files,
            Some(_) | None => sources
                .iter()
                .map(|(file, current)| Ok((file.clone(), current.snapshot(file)?)))
                .collect::<Result<_, String>>()?,
        };
        let mut edits = self.edits(&sources, &baseline);
        let pages = self.patched_pages(&mut edits)?;
        let every_route = edits.gaps.iter().any(|gap| gap.routes.is_none());
        let stale: BTreeSet<&String> = edits
            .gaps
            .iter()
            .flat_map(|gap| gap.routes.iter().flatten())
            .collect();

        let mut files = BTreeMap::new();
        let mut routes = Vec::new();
        let mut kept = Vec::new();
        let mut edges = Vec::new();
        let mut components = Vec::new();
        let mut screens = Vec::new();
        for (row, page) in self.rows.iter().zip(pages) {
            let stale = every_route || stale.contains(&row.route);
            if let Some(error) = page.unreadable.filter(|_| !stale) {
                return Err(error);
            }
            let built = self.build_page(row, &page.html, edges.len(), stale)?;
            for path in [&row.html, &built.source] {
                if !files.contains_key(path) {
                    files.insert(path.clone(), self.file(path, &sources)?);
                }
            }
            routes.push(json!({
                "route": row.route,
                "html": row.html,
                "source": built.source,
                "links": built.links,
            }));
            kept.push(KeptRoute {
                route: row.route.clone(),
                html: row.html.clone(),
                source: built.source,
                edge_count: built.edges.len(),
            });
            components.push(built.component);
            screens.push(built.screen);
            edges.extend(built.edges);
        }
        components.sort_by(|a, b| order(&a.id, &b.id));
        screens.sort_by(|a, b| order(&a.id, &b.id));
        edges.sort_by(|a, b| order(&a.id, &b.id));
        let mut files: Vec<SourceFile> = files.into_values().collect();
        files.sort_by(|a, b| order(&a.path, &b.path));
        let state = SourceState {
            version: 1,
            build: self.build.clone(),
            files: baseline,
            reuse: Some(Reuse {
                clean: edits.gaps.is_empty(),
                routes: kept,
            }),
        };
        Ok(Whole {
            model: model(files, screens, components, edges, &edits.gaps),
            routes,
            source_state: serde_json::to_value(state).map_err(|error| error.to_string())?,
        })
    }

    fn file(&self, path: &str, sources: &[(String, Current)]) -> Result<SourceFile, String> {
        let known = self.build.get(path).or_else(|| {
            sources
                .iter()
                .find(|(file, _)| file == path)
                .map(|(_, current)| &current.sha256)
        });
        let sha256 = match known {
            Some(sha256) => sha256.clone(),
            None => digest(&read(&self.root.join(path))?),
        };
        Ok(source_file(path, sha256))
    }

    /// The page that is the only change since the baseline, when the kept routes can stand
    /// for the others.
    fn reuse(
        &self,
        prior: &SourceState,
        changed: Option<&[String]>,
        sources: &mut Option<Vec<(String, Current)>>,
    ) -> Result<Option<Extracted>, String> {
        let Some(reuse) = prior.reuse.as_ref().filter(|reuse| reuse.clean) else {
            return Ok(None);
        };
        let same_routes = reuse.routes.len() == self.rows.len()
            && self.rows.iter().zip(&reuse.routes).all(|(row, kept)| {
                kept.route == row.route
                    && kept.html == row.html
                    && kept.source == self.source_of(row)
            });
        if prior.build != self.build || !same_routes {
            return Ok(None);
        }
        let change = match changed {
            Some(changed) => self.listed_change(prior, changed)?,
            None => {
                let scanned = sources.insert(self.sources()?);
                scanned_change(prior, scanned)
            }
        };
        let (file, current) = match change {
            Change::Several => return Ok(None),
            Change::None => return Ok(Some(Extracted::Unchanged)),
            Change::Page(file, current) => (file, current),
        };
        let edit = prior
            .files
            .get(&file)
            .and_then(|before| compare(&file, before, &current, &self.routes));
        let Some(Edit::Text(patch)) = edit else {
            return Ok(None);
        };
        let Some([route]) = patch.routes.as_deref() else {
            return Ok(None);
        };
        let Some(position) = self.rows.iter().position(|row| row.route == *route) else {
            return Ok(None);
        };
        let (row, kept) = (&self.rows[position], &reuse.routes[position]);
        if kept.source != file {
            return Ok(None);
        }
        let html = self.html(row)?;
        let Ok(place) = place_of(&html, &patch.before) else {
            return Ok(None);
        };
        let html = patched(&html, &place, &patch)?;
        let before = reuse.routes[..position]
            .iter()
            .map(|kept| kept.edge_count)
            .sum();
        let built = self.build_page(row, &html, before, false)?;
        if built.edges.len() != kept.edge_count {
            return Ok(None);
        }
        Ok(Some(Extracted::Page(Box::new(Page {
            component: built.component,
            screen: built.screen,
            edges: built.edges,
            source: source_file(&file, current.sha256),
            parsed: sorted_unique(vec![row.html.clone(), file]),
        }))))
    }

    fn listed_change(&self, prior: &SourceState, changed: &[String]) -> Result<Change, String> {
        let mut changed = changed.iter().filter(|file| is_source(file));
        let Some(file) = changed.next() else {
            return Ok(Change::None);
        };
        if changed.next().is_some() || !is_fixed_page(file) {
            return Ok(Change::Several);
        }
        let Some(before) = prior.files.get(file) else {
            return Ok(Change::Several);
        };
        let path = self.root.join(file);
        if !path.is_file() {
            return Ok(Change::Several);
        }
        let current = Current::read(&path)?;
        Ok(if current.sha256 == before.sha256 {
            Change::None
        } else {
            Change::Page(file.clone(), current)
        })
    }
}

enum Change {
    None,
    Page(String, Current),
    /// More than one page can differ, so the project is read whole.
    Several,
}

/// Whether a file is one page of its own, without parameters.
fn is_fixed_page(file: &str) -> bool {
    file.starts_with("src/pages/") && file.ends_with(".astro") && !file.contains('[')
}

fn scanned_change(prior: &SourceState, sources: &[(String, Current)]) -> Change {
    let mut changed = sources.iter().filter(|(file, current)| {
        prior
            .files
            .get(file)
            .is_none_or(|before| before.sha256 != current.sha256)
    });
    let first = changed.next();
    let several = changed.next().is_some();
    let present: BTreeSet<&String> = sources.iter().map(|(file, _)| file).collect();
    let removed = prior.files.keys().any(|file| !present.contains(file));
    match first {
        None if !removed => Change::None,
        Some((file, current))
            if !several && !removed && is_fixed_page(file) && prior.files.contains_key(file) =>
        {
            let current = Current {
                sha256: current.sha256.clone(),
                texts: current.texts.clone(),
            };
            Change::Page(file.clone(), current)
        }
        Some(_) | None => Change::Several,
    }
}

pub(super) fn source_file(path: &str, sha256: String) -> SourceFile {
    SourceFile {
        path: path.to_owned(),
        language: if has_extension(path, &["html", "md", "mdx"]) {
            Language::Html
        } else {
            Language::Typescript
        },
        sha256,
        imports: Vec::new(),
    }
}

fn model(
    files: Vec<SourceFile>,
    screens: Vec<Screen>,
    components: Vec<Component>,
    edges: Vec<Edge>,
    gaps: &[Gap],
) -> SourceModel {
    let mut diagnostics = vec![Diagnostic {
        code: "astro-static-materialized-html".to_owned(),
        message: "Route content is read from the static build output and correlated with Astro page sources; dynamic client behavior, unsupported elements and utility styles remain placeholders or unresolved.".to_owned(),
        location: None,
    }];
    diagnostics.extend(gaps.iter().take(20).map(|gap| Diagnostic {
        code: "astro-source-invalidation-unresolved".to_owned(),
        message: format!("{}: {}", gap.file, gap.reason),
        location: None,
    }));
    SourceModel {
        files,
        screens,
        components,
        edges,
        diagnostics,
        ..empty_model(Extractor {
            name: "dui-astro-static".to_owned(),
            version: "0.2.0".to_owned(),
        })
    }
}

pub(super) fn empty_model(extractor: Extractor) -> SourceModel {
    SourceModel {
        schema_version: 1,
        extractor,
        files: Vec::new(),
        screens: Vec::new(),
        components: Vec::new(),
        document_style: None,
        document_ancestry: Vec::new(),
        built_css_cascade: None,
        motion: Vec::new(),
        animations: Vec::new(),
        item_schemas: Vec::new(),
        session_reads: Vec::new(),
        session_writes: Vec::new(),
        fetch_reads: Vec::new(),
        tokens: Vec::new(),
        edges: Vec::new(),
        redirect_edges: Vec::new(),
        diagnostics: Vec::new(),
        mock_values: Vec::new(),
        viewport_values: Vec::new(),
        environment: None,
        executed_document: None,
        text_selection: None,
    }
}

/// Reads the whole project. A state from the same build is the baseline for its sources.
pub(super) fn extract(root: &Path, state: Option<&Value>) -> Result<Whole, String> {
    let site = Site::open(root)?;
    let sources = site.sources()?;
    site.whole(state.and_then(read_state), sources)
}

/// Reads only what changed since `state` when that is one page or nothing, else the whole
/// project. `changed` lists the changed paths; without it the sources are compared.
pub(super) fn extract_changes(
    root: &Path,
    state: &Value,
    changed: Option<&[String]>,
) -> Result<Extracted, String> {
    let site = Site::open(root)?;
    let prior = read_state(state);
    let mut sources = None;
    if let Some(prior) = &prior
        && let Some(reused) = site.reuse(prior, changed, &mut sources)?
    {
        return Ok(reused);
    }
    let sources = match sources {
        Some(sources) => sources,
        None => site.sources()?,
    };
    Ok(Extracted::Whole(Box::new(site.whole(prior, sources)?)))
}
