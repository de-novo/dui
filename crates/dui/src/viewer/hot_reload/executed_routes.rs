//! Keeps the screens that only the project's own router knows. An analysis of the sources does
//! not run the router, so it finds fewer of them than the map did. The archive does not record
//! every input of a router run, so nothing proves that its routes still hold: the router runs
//! again in the background, and only a success replaces what is known. After that a save that
//! changes only display text or style values starts no run.

use super::source_scan::{compiled_source, generated_output, scan_sources};
use crate::executed_routes::{
    ExecutedRouteReport, Shapes, apply, can_help_a_slow_router, shape, shapes,
};
use dui_core::source_model::{
    Component, Diagnostic, EdgeTarget, Node, Placeholder, RedirectEdge, Screen, SourceModel,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread,
    time::{Duration, Instant},
};

/// The router runs so long after the last save. Editors and generators write files in groups.
const QUIET: Duration = Duration::from_millis(500);
/// So long after the first change it runs in any case, also when saves never stop or a page is
/// always being drawn.
const LIMIT: Duration = Duration::from_secs(10);

/// When the files changed that no run of the router has seen.
#[derive(Clone, Copy)]
struct Changed {
    /// The first save. None after opening, when no picture waits for the routes.
    first: Option<Instant>,
    last: Instant,
}

impl Changed {
    /// Whether the router runs now. The pictures of the pages go first.
    fn is_due(&self, is_busy: bool, now: Instant) -> bool {
        (self.first).is_some_and(|first| now.duration_since(first) >= LIMIT)
            || (!is_busy && now.duration_since(self.last) >= QUIET)
    }
}

/// What an analysis of the sources says of routes in an object, before the router ran.
const STATIC: [&str; 3] = ["unresolved-route", "unsupported-route", "duplicate-route"];
/// What a run of the router says.
const EXECUTED: [&str; 5] = [
    "unresolved-route",
    "unsupported-route",
    "redirect-route",
    "unsupported-dynamic-route-generator",
    "route-execution-unavailable",
];

/// Whether the map ran the router of the project, so that the sources alone lack screens.
pub(super) fn routes_come_later(discovery: &Value, entries: &[PathBuf]) -> bool {
    discovery["routeExecution"].is_object() && entries.len() == 1
}

/// The routes of the last run that succeeded.
struct Routes {
    screens: Vec<Screen>,
    redirects: Vec<RedirectEdge>,
    /// The components that stand for a page that nothing proves.
    unresolved: Vec<Component>,
    diagnostics: Vec<Diagnostic>,
    links: Links,
}

/// How links find their screen.
enum Links {
    /// The archive has them resolved, but not every pattern that its router knew.
    Archived(
        BTreeMap<String, (String, EdgeTarget, Option<String>)>,
        Vec<Diagnostic>,
    ),
    /// The patterns that the router also matches and that are no screen.
    Resolve(Vec<String>),
}

impl Routes {
    fn of(model: &SourceModel, links: Links) -> Self {
        let is_unresolved = |component: &&Component| component.id.starts_with("unresolved-route:");
        Self {
            screens: model.screens.clone(),
            redirects: model.redirect_edges.clone(),
            unresolved: (model.components.iter().filter(is_unresolved).cloned()).collect(),
            diagnostics: with_code(model, &EXECUTED),
            links,
        }
    }

    fn archived(model: &SourceModel) -> Self {
        let edges = model.edges.iter().map(|edge| {
            let found = (edge.from.clone(), edge.to.clone(), edge.address.clone());
            (edge.id.clone(), found)
        });
        let links = Links::Archived(edges.collect(), with_code(model, &["unresolved-link"]));
        Self::of(model, links)
    }

    /// Puts the routes in the place of those that the sources alone show. A screen that only
    /// the sources have by now stays beside them.
    fn give(&self, project: &Path, model: &mut SourceModel) {
        let screens = self.screens.iter().filter_map(address);
        let known: BTreeSet<&str> = screens
            .chain(self.redirects.iter().map(|edge| edge.from.as_str()))
            .collect();
        (model.screens).retain(|screen| address(screen).is_some_and(|at| !known.contains(at)));
        let froms: BTreeSet<&str> = self
            .redirects
            .iter()
            .map(|edge| edge.from.as_str())
            .collect();
        (model.redirect_edges).retain(|edge| !froms.contains(edge.from.as_str()));
        (model.diagnostics).retain(|diagnostic| !STATIC.contains(&diagnostic.code.as_str()));

        let mut components: BTreeSet<String> = (model
            .components
            .iter()
            .map(|component| component.id.clone()))
        .collect();
        for component in &self.unresolved {
            if components.insert(component.id.clone()) {
                model.components.push(component.clone());
            }
        }
        for screen in &self.screens {
            let mut screen = screen.clone();
            if components.insert(screen.component.clone()) {
                model.components.push(gone(&screen));
            }
            (screen.layout_chain).retain(|layout| components.contains(layout));
            model.screens.push(screen);
        }
        (model.redirect_edges).extend(self.redirects.iter().cloned());
        (model.diagnostics).extend(self.diagnostics.iter().cloned());
        model.components.sort_by(|a, b| a.id.cmp(&b.id));
        model.screens.sort_by(|a, b| a.id.cmp(&b.id));
        model.redirect_edges.sort_by(|a, b| a.id.cmp(&b.id));

        match &self.links {
            Links::Resolve(others) => crate::map_links::resolve(project, model, others),
            Links::Archived(edges, diagnostics) => {
                // A link that is new waits for the router.
                for edge in &mut model.edges {
                    if let Some((from, to, address)) = edges.get(&edge.id)
                        && *from == edge.from
                    {
                        edge.to = to.clone();
                        edge.address.clone_from(address);
                    }
                }
                model.diagnostics.extend(diagnostics.iter().cloned());
            }
        }
    }
}

fn with_code(model: &SourceModel, codes: &[&str]) -> Vec<Diagnostic> {
    let found = model.diagnostics.iter();
    let found = found.filter(|diagnostic| codes.contains(&diagnostic.code.as_str()));
    found.cloned().collect()
}

fn address(screen: &Screen) -> Option<&str> {
    let address = screen.route.as_ref().or(screen.route_template.as_ref());
    address.map(String::as_str)
}

/// Stands for the component of a route until the router says what became of it.
fn gone(screen: &Screen) -> Component {
    let id = screen.component.clone();
    let name = id.rsplit('#').next().unwrap_or(&id).to_owned();
    Component {
        name,
        location: screen.location.clone(),
        slots: Vec::new(),
        root: Node::Placeholder(Placeholder {
            id: format!("{id}@0"),
            reason: "the sources no longer have the component of this route".into(),
            subject: Some("unresolved route".into()),
            location: screen.location.clone(),
        }),
        id,
    }
}

/// Lets everything else on a busy computer go first. The processes that the thread starts inherit
/// it. Linux alone counts it for each thread.
fn stand_back() {
    #[cfg(target_os = "linux")]
    // SAFETY: the call takes numbers only, and 0 is the calling thread.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 19);
    }
}

/// Runs the router on a model of the sources, which it changes.
pub(super) type RunRouter = fn(&Path, &Path, &Path, &mut SourceModel) -> ExecutedRouteReport;

/// A run that ended, with the sources as it found them.
type Ended = (SourceModel, ExecutedRouteReport, Shapes);

/// The routes of a session, and the run that looks for newer ones.
pub(super) struct ExecutedRoutes {
    project: PathBuf,
    source_root: PathBuf,
    entry: PathBuf,
    run: RunRouter,
    /// `--no-execute` runs nothing.
    may_run: bool,
    routes: Option<Routes>,
    /// The sources alone, as the last analysis found them.
    sources: Option<SourceModel>,
    /// The content of each file that was heard of, as a hash.
    heard: BTreeMap<String, u64>,
    /// The sources as the last run found them. Empty during a run and after one that failed, so
    /// that every save counts.
    seen: Shapes,
    /// What may have changed the routes. None when a run has seen everything.
    changed: Option<Changed>,
    /// Something that can help a slow router changed since the last run began.
    can_help: bool,
    /// The last run ended at a limit. The next one waits for a change that can help.
    is_limited: bool,
    running: Option<Receiver<Ended>>,
    note: Option<Value>,
}

impl ExecutedRoutes {
    /// None for a project whose router did not run for the map.
    pub(super) fn start(
        archive: &SourceModel,
        discovery: &Value,
        (project, source_root): (&Path, &Path),
        entries: &[PathBuf],
        may_run: bool,
    ) -> Option<Self> {
        if !routes_come_later(discovery, entries) {
            return None;
        }
        let entry = entries.first()?;
        let executed = discovery["routeExecution"]["executed"] == true;
        let note = json!({"status":"unconfirmed","reason":"routes-from-the-saved-map"});
        Some(Self {
            project: project.to_owned(),
            source_root: source_root.to_owned(),
            entry: entry.clone(),
            run: apply,
            may_run,
            routes: executed.then(|| Routes::archived(archive)),
            sources: None,
            heard: BTreeMap::new(),
            seen: Shapes::new(),
            changed: Some(Changed {
                first: None,
                last: Instant::now(),
            }),
            can_help: false,
            is_limited: false,
            running: None,
            note: executed.then_some(note),
        })
    }

    /// Why the routes may be older than the sources.
    pub(super) fn note(&self) -> Option<&Value> {
        self.note.as_ref()
    }

    /// Adds the routes to `model`, a new analysis of the sources.
    pub(super) fn complete(&mut self, model: &mut SourceModel) {
        self.sources = Some(model.clone());
        self.give(model);
    }

    fn give(&self, model: &mut SourceModel) {
        match &self.routes {
            Some(routes) => routes.give(&self.project, model),
            None => crate::map_links::resolve(&self.project, model, &[]),
        }
    }

    /// Hears of changed files. Each can be an input of the router's build, unless only what it
    /// shows has changed since the last run.
    pub(super) fn hear(&mut self, files: &[String], now: Instant) {
        let mut is_news = false;
        for file in files.iter().filter(|file| !generated_output(file)) {
            if self.is_news(file) && !self.keeps_the_routes(file) {
                is_news = true;
                self.can_help |= (self.sources.as_ref())
                    .is_none_or(|sources| can_help_a_slow_router(&self.source_root, sources, file));
            }
        }
        // The note of the limit stays: it says what helps.
        if !is_news || (self.is_limited && !self.can_help) {
            return;
        }
        let first = self.changed.and_then(|changed| changed.first);
        self.changed = Some(Changed {
            first: first.or(Some(now)),
            last: now,
        });
        if self.routes.is_some() {
            self.note =
                Some(json!({"status":"old","reason":"sources-changed-after-the-router-ran"}));
        }
    }

    /// Whether `file` has other content than when it was last heard of. The router's build can write
    /// files of its own into the project, and must not start itself again with them.
    fn is_news(&mut self, file: &str) -> bool {
        let Ok(content) = fs::read(self.source_root.join(file)) else {
            self.heard.remove(file);
            return true;
        };
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        let hash = hasher.finish();
        self.heard.insert(file.to_owned(), hash) != Some(hash)
    }

    /// Whether `file` differs only in display text or style values from what the last run saw.
    fn keeps_the_routes(&self, file: &str) -> bool {
        let seen = self.seen.get(file);
        seen.is_some() && shape(&self.source_root, file).as_ref() == seen
    }

    /// Takes in a run that ended and starts the next one if the routes may have changed. The
    /// answer is the model with new routes.
    pub(super) fn follow(&mut self, is_busy: bool, now: Instant) -> Option<SourceModel> {
        let ended = self.running.as_ref().map(Receiver::try_recv);
        let has_ended = ended.is_some();
        let news = match ended {
            Some(Err(TryRecvError::Empty)) => return None,
            Some(Ok((model, report, seen))) => self.take(&model, report, seen),
            Some(Err(TryRecvError::Disconnected)) => {
                self.fail("route-run-ended-without-an-answer");
                None
            }
            None => None,
        };
        if has_ended {
            self.running = None;
        }
        let is_due = (self.changed).is_some_and(|changed| changed.is_due(is_busy, now));
        if self.may_run && is_due {
            self.begin();
        }
        news
    }

    fn begin(&mut self) {
        let Some(mut model) = self.sources.clone() else {
            return;
        };
        self.changed = None;
        self.can_help = false;
        self.is_limited = false;
        self.seen.clear();
        let (send, receive) = channel();
        let (run, project) = (self.run, self.project.clone());
        let (source_root, entry) = (self.source_root.clone(), self.entry.clone());
        thread::spawn(move || {
            stand_back();
            // Read first: what is saved from now on differs from it. The model does not list
            // the style sheets of the sources.
            let files = scan_sources(&source_root).into_keys();
            let seen = shapes(&source_root, files.filter(|file| compiled_source(file)));
            let report = run(&project, &source_root, &entry, &mut model);
            // Nobody waits for it when the session has ended.
            send.send((model, report, seen)).ok();
        });
        self.running = Some(receive);
    }

    fn take(
        &mut self,
        model: &SourceModel,
        report: ExecutedRouteReport,
        seen: Shapes,
    ) -> Option<SourceModel> {
        if report.hit_limit {
            self.is_limited = true;
            if !self.can_help {
                self.changed = None;
            }
        }
        if report.attempted && !report.executed {
            self.fail(report.reason.as_deref().unwrap_or("route-execution-failed"));
            return None;
        }
        self.seen = seen;
        // Without a router the sources alone say which screens there are.
        self.routes = (report.executed).then(|| Routes::of(model, Links::Resolve(report.others)));
        if self.changed.is_none() || self.routes.is_none() {
            self.note = None;
        }
        let mut model = self.sources.clone()?;
        self.give(&mut model);
        Some(model)
    }

    /// The known routes stay.
    fn fail(&mut self, reason: &str) {
        let status = if self.is_limited { "limited" } else { "failed" };
        self.note = Some(json!({"status":status,"reason":reason}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::hot_reload::test_support::{component, location, model, source_file};
    use dui_core::source_model::Origin;

    fn screen(route: &str, name: &str) -> Screen {
        Screen {
            id: format!("route:{route}"),
            name: name.into(),
            route: Some(route.into()),
            route_template: None,
            component: format!("pages.tsx#{name}"),
            layout_chain: Vec::new(),
            ends_at: None,
            shown_state: None,
            departures: Vec::new(),
            origin: Origin::Syntax,
            location: location("router.tsx"),
        }
    }

    /// The sources with these pages. No analysis finds a route of them.
    fn sources(pages: &[(&str, &str)]) -> SourceModel {
        let page = |(name, text): &(&str, &str)| {
            component(&format!("pages.tsx#{name}"), "pages.tsx", text)
        };
        model(vec![], pages.iter().map(page).collect())
    }

    /// A session of an archive with the screens `/orders` and `/login`.
    fn session(run: RunRouter, may_run: bool) -> (ExecutedRoutes, SourceModel) {
        let mut archive = sources(&[("Login", "one"), ("Orders", "one")]);
        archive.screens = vec![screen("/login", "Login"), screen("/orders", "Orders")];
        let discovery = json!({"routeExecution":{"executed":true}});
        let folder = Path::new("project");
        let entries = [PathBuf::from("main.tsx")];
        let mut routes =
            ExecutedRoutes::start(&archive, &discovery, (folder, folder), &entries, may_run)
                .expect("the router ran for the map");
        routes.run = run;
        (routes, archive)
    }

    fn ids(model: &SourceModel) -> Vec<&str> {
        model
            .screens
            .iter()
            .map(|screen| screen.id.as_str())
            .collect()
    }

    fn no_run(_: &Path, _: &Path, _: &Path, _: &mut SourceModel) -> ExecutedRouteReport {
        panic!("nothing runs")
    }

    /// The route `/orders` is gone, and `/new` came.
    fn moved(_: &Path, _: &Path, _: &Path, model: &mut SourceModel) -> ExecutedRouteReport {
        model.screens = vec![screen("/login", "Login"), screen("/new", "Orders")];
        ExecutedRouteReport {
            attempted: true,
            executed: true,
            ..Default::default()
        }
    }

    fn broken(_: &Path, _: &Path, _: &Path, _: &mut SourceModel) -> ExecutedRouteReport {
        ExecutedRouteReport {
            attempted: true,
            reason: Some("router.tsx does not compile".into()),
            ..Default::default()
        }
    }

    /// Starts the run that is due and waits for its end.
    fn finished(routes: &mut ExecutedRoutes, now: Instant) -> Option<SourceModel> {
        assert_eq!(routes.follow(false, now), None);
        let receiver = routes.running.take().expect("a run");
        let answer = receiver.recv().expect("an answer");
        let (send, receive) = channel();
        send.send(answer).expect("the answer");
        routes.running = Some(receive);
        routes.follow(false, now)
    }

    #[test]
    fn an_analysis_of_the_same_sources_keeps_the_archive() {
        let (mut routes, archive) = session(no_run, false);
        let mut again = sources(&[("Login", "one"), ("Orders", "one")]);
        routes.complete(&mut again);
        assert_eq!(again, archive);
        let later = Instant::now() + LIMIT * 2;
        assert_eq!(routes.follow(false, later), None, "--no-execute");
        assert!(routes.running.is_none());
        assert_eq!(routes.note().expect("a note")["status"], "unconfirmed");
    }

    #[test]
    fn a_saved_page_shows_at_once_and_its_routes_are_old() {
        let (mut routes, _) = session(no_run, true);
        routes.hear(&["pages.tsx".into()], Instant::now());
        let mut saved = sources(&[("Orders", "two")]);
        routes.complete(&mut saved);
        assert_eq!(ids(&saved), ["route:/login", "route:/orders"]);
        let root = |id| &saved.component(id).expect("a component").root;
        let reason = |id| match root(id) {
            Node::Placeholder(placeholder) => placeholder.reason.as_str(),
            _ => panic!("a placeholder"),
        };
        assert_eq!(reason("pages.tsx#Orders"), "two");
        assert!(reason("pages.tsx#Login").contains("no longer"));
        assert_eq!(routes.note().expect("a note")["status"], "old");
    }

    #[test]
    fn a_successful_run_brings_new_routes_and_takes_old_ones_away() {
        let (mut routes, _) = session(moved, true);
        let mut sources = sources(&[("Login", "one"), ("Orders", "two")]);
        routes.complete(&mut sources);
        let now = Instant::now() + QUIET;
        let model = finished(&mut routes, now).expect("new routes");
        assert_eq!(ids(&model), ["route:/login", "route:/new"]);
        assert_eq!(routes.note(), None);
        assert_eq!(routes.follow(false, now + LIMIT * 2), None);
        assert!(routes.running.is_none(), "nothing changed since");
    }

    #[test]
    fn a_failed_run_keeps_the_routes_and_waits_for_the_next_change() {
        let (mut routes, archive) = session(broken, true);
        let mut again = sources(&[("Login", "one"), ("Orders", "one")]);
        routes.complete(&mut again);
        let now = Instant::now() + QUIET;
        assert_eq!(finished(&mut routes, now), None);
        let note = routes.note().expect("a note");
        assert_eq!(note["status"], "failed");
        assert_eq!(note["reason"], "router.tsx does not compile");
        let mut again = sources(&[("Login", "one"), ("Orders", "one")]);
        routes.complete(&mut again);
        assert_eq!(again, archive);

        assert_eq!(routes.follow(false, now + LIMIT * 2), None);
        assert!(routes.running.is_none(), "no second try");
        routes.hear(&["dist/app.js".into()], now);
        assert_eq!(routes.follow(false, now + LIMIT * 2), None);
        assert!(routes.running.is_none(), "a build output is no input");
        routes.hear(&["vite.config.ts".into()], now);
        assert_eq!(routes.follow(false, now + QUIET), None);
        assert!(routes.running.is_some());
    }

    const AT_THE_LIMIT: &str = "timeout-exceeded: used 90s of CPU time (route probe build)";

    fn slow(_: &Path, _: &Path, _: &Path, _: &mut SourceModel) -> ExecutedRouteReport {
        ExecutedRouteReport {
            attempted: true,
            hit_limit: true,
            reason: Some(AT_THE_LIMIT.into()),
            ..Default::default()
        }
    }

    /// A project folder whose sources are a page, a style sheet and a file with the router.
    fn project() -> (tempfile::TempDir, SourceModel) {
        let folder = tempfile::tempdir().expect("project");
        let router = "import { createBrowserRouter } from 'react-router';";
        fs::write(folder.path().join("router.tsx"), router).expect("written");
        let mut sources = sources(&[("Login", "one"), ("Orders", "one")]);
        let files = ["app.css", "pages.tsx", "router.tsx"];
        sources.files = files.map(|path| source_file(path, "", &[])).into();
        (folder, sources)
    }

    fn save(routes: &mut ExecutedRoutes, file: &str, text: &str, now: Instant) {
        let path = routes.source_root.join(file);
        let before = fs::read_to_string(&path).unwrap_or_default();
        fs::write(path, format!("{before}{text}")).expect("written");
        routes.hear(&[file.into()], now);
    }

    /// Whether a run starts for a save of `file` after `run`.
    fn starts_again(run: RunRouter, file: &str) -> bool {
        let (folder, mut model) = project();
        let (mut routes, _) = session(run, true);
        routes.source_root = folder.path().to_owned();
        routes.complete(&mut model);
        let now = Instant::now() + QUIET;
        assert_eq!(finished(&mut routes, now), None);
        let failed = routes.note().cloned();
        save(&mut routes, file, "\n// saved", now);
        assert_eq!(routes.follow(false, now + LIMIT), None);
        let starts = routes.running.is_some();
        assert!(
            starts || routes.note().cloned() == failed,
            "the reason stays"
        );
        starts
    }

    #[test]
    fn a_run_that_ended_at_a_limit_waits_for_a_file_that_can_help() {
        for file in ["pages.tsx", "app.css"] {
            assert!(!starts_again(slow, file), "{file}");
        }
        let files = [
            "router.tsx",
            "package.json",
            "pnpm-lock.yaml",
            "vite.config.ts",
            "new.tsx",
            ".env",
        ];
        for file in files {
            assert!(starts_again(slow, file), "{file}");
        }
    }

    #[test]
    fn a_run_that_failed_by_an_error_starts_again_after_any_save() {
        for file in ["pages.tsx", "app.css", "router.tsx"] {
            assert!(starts_again(broken, file), "{file}");
        }
    }

    /// How many runs start for each save of `file` after a run that succeeded.
    fn starts(file: &str, saves: &[&str]) -> Vec<usize> {
        let (folder, mut model) = project();
        let page = "export const Orders = () => <p className=\"p-2\">Orders</p>;";
        fs::write(folder.path().join("pages.tsx"), page).expect("written");
        fs::write(folder.path().join("app.css"), "p { color: red }").expect("written");
        model.files.retain(|file| file.path != "app.css");
        let (mut routes, _) = session(moved, true);
        routes.source_root = folder.path().to_owned();
        routes.complete(&mut model);
        let mut now = Instant::now() + QUIET;
        finished(&mut routes, now).expect("new routes");
        let count = |text: &&str| {
            fs::write(folder.path().join(file), text).expect("written");
            routes.hear(&[file.into()], now);
            let was_old = routes.note().is_some();
            now += LIMIT;
            let mut starts = 0;
            while routes.changed.is_some() {
                finished(&mut routes, now).expect("new routes");
                starts += 1;
            }
            assert_eq!(
                was_old,
                starts > 0,
                "the note says when the routes may be old"
            );
            starts
        };
        saves.iter().map(count).collect()
    }

    #[test]
    fn a_saved_text_or_style_starts_no_run_and_a_saved_route_starts_one() {
        let page = |class: &str, text: &str, more: &str| {
            format!("export const Orders = () => <p className=\"{class}\">{text}</p>;{more}")
        };
        let pages = [
            page("p-2", "All orders", ""),
            page("p-4", "All orders", ""),
            page("p-4", "All orders", "export const PATH = '/orders';"),
            page("p-4", "Orders", "export const PATH = '/orders';"),
            page("p-4", "Orders", "export const PATH = '/bills';"),
            page("p-4", "Bills", "import './more';"),
        ];
        let pages = pages.each_ref().map(String::as_str);
        assert_eq!(starts("pages.tsx", &pages), [0, 0, 1, 0, 1, 1]);
        let sheets = ["p { color: blue }", "@import 'more.css'; p { color: blue }"];
        assert_eq!(starts("app.css", &sheets), [0, 1]);
        let router = "import { createBrowserRouter } from 'react-router';";
        let commented = format!("{router}\n// text");
        assert_eq!(starts("router.tsx", &[&commented, router]), [1, 1]);
        assert_eq!(starts("new.tsx", &["export const a = 1;"]), [1]);
        assert_eq!(starts(".env", &["A=1"]), [1]);
    }

    #[test]
    fn a_saved_text_during_a_run_or_after_a_failed_one_starts_a_run() {
        for (run, has_failed) in [(moved as RunRouter, false), (broken as RunRouter, true)] {
            let (folder, mut model) = project();
            let page = |text| format!("export const Orders = () => <p>{text}</p>;");
            let path = folder.path().join("pages.tsx");
            fs::write(&path, page("one")).expect("written");
            let (mut routes, _) = session(moved, true);
            routes.source_root = folder.path().to_owned();
            routes.complete(&mut model);
            let now = Instant::now() + QUIET;
            finished(&mut routes, now).expect("new routes");
            routes.run = run;
            save(&mut routes, ".env", "A=1", now);
            assert_eq!(routes.follow(false, now + LIMIT), None);
            assert!(routes.running.is_some());
            // The run that goes on may have read the page already, or not yet.
            fs::write(&path, page("two")).expect("written");
            routes.hear(&["pages.tsx".into()], now);
            assert!(routes.changed.is_some(), "a save during a run");
            routes.changed = None;
            while routes.running.is_some() {
                thread::yield_now();
                routes.follow(true, now);
            }
            fs::write(&path, page("three")).expect("written");
            routes.hear(&["pages.tsx".into()], now);
            assert_eq!(routes.changed.is_some(), has_failed, "a save after it");
        }
    }

    #[test]
    fn a_save_during_a_run_that_ends_at_a_limit_counts_only_if_it_can_help() {
        for (file, starts) in [("pages.tsx", false), ("router.tsx", true)] {
            let (folder, mut model) = project();
            let (mut routes, _) = session(slow, true);
            routes.source_root = folder.path().to_owned();
            routes.complete(&mut model);
            let now = Instant::now() + QUIET;
            assert_eq!(routes.follow(false, now), None);
            save(&mut routes, file, "\n// saved", now);
            while routes.running.is_some() && routes.note().expect("a note")["status"] != "limited"
            {
                thread::yield_now();
                assert_eq!(routes.follow(true, now), None);
            }
            assert_eq!(routes.note().expect("a note")["reason"], AT_THE_LIMIT);
            assert_eq!(routes.follow(false, now + LIMIT), None);
            assert_eq!(routes.running.is_some(), starts, "{file}");
        }
    }

    #[test]
    fn a_file_that_the_build_writes_again_is_no_change() {
        let folder = tempfile::tempdir().expect("project");
        let (mut routes, _) = session(moved, true);
        routes.source_root = folder.path().to_owned();
        routes.complete(&mut sources(&[("Login", "one"), ("Orders", "one")]));
        let now = Instant::now();
        let runs = |routes: &mut ExecutedRoutes, text: &str| {
            fs::write(folder.path().join("auto-imports.d.ts"), text).expect("written");
            routes.changed = None;
            routes.hear(&["auto-imports.d.ts".into()], now);
            routes.changed.is_some()
        };
        assert!(runs(&mut routes, "first"));
        assert!(!runs(&mut routes, "first"), "the same content");
        assert!(runs(&mut routes, "second"));
        assert!(runs(&mut routes, "first"), "it is other content again");
    }

    #[test]
    fn a_save_during_a_run_keeps_the_mark_until_the_next_one() {
        let (mut routes, _) = session(moved, true);
        let mut before = sources(&[("Login", "one"), ("Orders", "one")]);
        routes.complete(&mut before);
        let now = Instant::now() + QUIET;
        assert_eq!(routes.follow(false, now), None);
        routes.hear(&["pages.tsx".into()], now);
        let mut saved = sources(&[("Login", "one"), ("Orders", "two")]);
        routes.complete(&mut saved);
        let mut news = None;
        while news.is_none() {
            thread::yield_now();
            news = routes.follow(true, now);
        }
        let news = news.expect("new routes");
        assert_eq!(ids(&news), ["route:/login", "route:/new"]);
        assert_eq!(news.components, saved.components, "the save stays");
        assert_eq!(routes.note().expect("a note")["status"], "old");
    }

    #[test]
    fn the_router_waits_for_pictures_and_saves_but_not_for_ever() {
        let start = Instant::now();
        let opened = Changed {
            first: None,
            last: start,
        };
        assert!(!opened.is_due(false, start));
        assert!(opened.is_due(false, start + QUIET));
        assert!(!opened.is_due(true, start + LIMIT * 9), "no save waits");

        // A save every 400 ms, and pages that are always being drawn.
        let step = Duration::from_millis(400);
        let begins = (0..100).map(|n| start + step * n).find(|now| {
            let saves = Changed {
                first: Some(start),
                last: *now,
            };
            saves.is_due(true, *now)
        });
        assert_eq!(begins.expect("a run") - start, LIMIT);
    }
}
