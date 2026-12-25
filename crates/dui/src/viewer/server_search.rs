//! Finds the server that the developer runs for a project, without being told: a process that
//! works in the folder of the project, listens on this computer and answers the addresses of
//! the screens with a document. It can start after dui, and end before it.

use super::live::LiveServer;
use crate::{
    loopback::{self, Listener},
    served_page::{local_origin, server_at},
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use url::{Position, Url};

/// How often the listening processes are looked at.
const LOOK: Duration = Duration::from_secs(2);
/// How long a server may take to answer. The first question can make it build the page.
const ANSWER: Duration = Duration::from_secs(10);
/// How many screens a server is asked for.
const ROUTES: usize = 4;
/// How often a process is asked that did not answer with a document. The time between two
/// questions doubles, so the last one comes some minutes after the first.
const QUESTIONS: u32 = 8;

/// Counts the servers, for the numbers of their pictures.
#[derive(Clone, Default)]
pub(super) struct Servers(Arc<AtomicU64>);

impl Servers {
    fn add(&self, origin: Url) -> LiveServer {
        LiveServer::nth(origin, self.0.fetch_add(1, Ordering::SeqCst) + 1)
    }
}

/// The search for the server of one run.
#[derive(Clone)]
pub(super) struct ServerSearch(Arc<Inner>);

struct Inner {
    project: PathBuf,
    routes: Vec<String>,
    servers: Servers,
    known: Mutex<Known>,
}

#[derive(Default)]
struct Known {
    server: Option<((u32, String), LiveServer)>,
    /// When the last look ended.
    looked: Option<Instant>,
    is_looking: bool,
    /// The processes that did not answer like the server of the project.
    others: BTreeMap<(u32, String), Other>,
}

struct Other {
    questions: u32,
    next: Instant,
}

impl ServerSearch {
    /// Looks for the server of `project`, whose screens have `routes`.
    pub(super) fn new(project: &Path, routes: &[String], servers: Servers) -> Self {
        Self(Arc::new(Inner {
            project: project.canonicalize().unwrap_or_else(|_| project.into()),
            routes: asked(routes),
            servers,
            known: Mutex::default(),
        }))
    }

    /// The server that is known now. Looks again beside it when the last look is some time ago.
    /// A new process at the same address must prove ownership and answer again.
    pub(super) fn server(&self) -> Option<LiveServer> {
        let mut known = self.0.known.lock().ok()?;
        if !known.is_looking && known.looked.is_none_or(|looked| looked.elapsed() >= LOOK) {
            known.is_looking = true;
            let inner = Arc::clone(&self.0);
            thread::spawn(move || inner.look());
        }
        known.server.as_ref().map(|(_, live)| live.clone())
    }
}

/// The screens whose addresses tell the server of the project from another one. Many answer
/// something at `/`, so it is asked for only when there is no other.
fn asked(routes: &[String]) -> Vec<String> {
    let named: Vec<_> = routes.iter().filter(|route| *route != "/").collect();
    if named.is_empty() {
        return vec!["/".to_owned()];
    }
    named.into_iter().take(ROUTES).cloned().collect()
}

impl Inner {
    fn look(&self) {
        let found = self.find(&loopback::listeners().unwrap_or_default());
        let Ok(mut known) = self.known.lock() else {
            return;
        };
        if let Some((listener, origin)) = found {
            eprintln!(
                "dui: the screens come from {origin} now ({}, process {}); --server names another one",
                listener.program, listener.process
            );
            known.server = Some((identity(&listener), self.servers.add(origin)));
        }
        known.looked = Some(Instant::now());
        known.is_looking = false;
    }

    /// A server that is not the known one, when that does not listen any more.
    fn find(&self, all: &[Listener]) -> Option<(Listener, Url)> {
        let candidates = candidates(&self.project, all);
        let asked = {
            let mut known = self.known.lock().ok()?;
            let is_known = |listener: &&Listener| {
                known
                    .server
                    .as_ref()
                    .is_some_and(|(at, _)| *at == identity(listener))
            };
            if candidates.iter().any(is_known) {
                return None;
            }
            if let Some((_, live)) = known.server.take() {
                live.disconnect();
            }
            let now = Instant::now();
            let is_due = |listener: &&Listener| {
                let other = known.others.get(&identity(listener));
                other.is_none_or(|other| other.questions < QUESTIONS && other.next <= now)
            };
            candidates.into_iter().filter(is_due).collect::<Vec<_>>()
        };
        let answered: Vec<_> = thread::scope(|scope| {
            let questions: Vec<_> = asked
                .iter()
                .map(|listener| scope.spawn(|| self.documents(listener)))
                .collect();
            let count =
                |question: thread::ScopedJoinHandle<'_, usize>| question.join().unwrap_or(0);
            questions.into_iter().map(count).collect()
        });
        self.remember_others(&asked, &answered);
        let best = chosen(&answered)?;
        let listener = (*asked.get(best)?).clone();
        let origin = local_origin(&format!("http://{}", listener.address)).ok()?;
        Some((listener, origin))
    }

    /// How many of the screens `listener` answers with a document.
    fn documents(&self, listener: &Listener) -> usize {
        let Ok(origin) = local_origin(&format!("http://{}", listener.address)) else {
            return 0;
        };
        let Some(server) = server_at(&origin) else {
            return 0;
        };
        let is_document = |route: &&String| {
            let Ok(url) = origin.join(route) else {
                return false;
            };
            if url.origin() != origin.origin() {
                return false;
            }
            let target = &url[Position::BeforePath..Position::AfterQuery];
            loopback::get_within(server, target, "document", ANSWER)
                .is_ok_and(|answer| answer.kind == "text/html")
        };
        self.routes.iter().filter(is_document).count()
    }

    fn remember_others(&self, asked: &[&Listener], answered: &[usize]) {
        let Ok(mut known) = self.known.lock() else {
            return;
        };
        for (listener, documents) in asked.iter().zip(answered) {
            if *documents > 0 {
                continue;
            }
            let now = Instant::now();
            let first = Other {
                questions: 0,
                next: now,
            };
            let other = known.others.entry(identity(listener)).or_insert(first);
            other.questions += 1;
            other.next = now + LOOK * 2u32.pow(other.questions.min(QUESTIONS));
        }
    }
}

fn identity(listener: &Listener) -> (u32, String) {
    (listener.process, listener.address.clone())
}

/// The working folder must match the canonical project exactly. A repository
/// root or a nested project can belong to an unrelated service.
fn candidates<'l>(project: &Path, all: &'l [Listener]) -> Vec<&'l Listener> {
    let own = std::process::id();
    all.iter()
        .filter(|listener| {
            listener.process != own
                && listener.parent != own
                && listener.program != "dui"
                && listener.folder == project
        })
        .collect()
}

/// The one with the most documents, and of equal ones the first.
fn chosen(answered: &[usize]) -> Option<usize> {
    let most = *answered.iter().max().filter(|most| **most > 0)?;
    answered.iter().position(|documents| *documents == most)
}

#[cfg(test)]
mod tests;
