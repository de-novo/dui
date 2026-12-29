//! Linux advisory preflight. No claim, check publication or merge operation.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod runner;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const WIDTH: usize = 4;
const REMOTE: &str = "https://github.com/de-novo/dui.git";

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

fn output(cmd: &mut Command) -> Result<String> {
    let out = cmd.output()?;
    if !out.status.success() {
        return Err(format!("{:?}: {}", out.status, String::from_utf8_lossy(&out.stderr)).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn git(repo: &Path, args: &[&str]) -> Result<String> {
    output(
        Command::new("timeout")
            .args([
                "-k",
                "5",
                "90",
                "git",
                "-c",
                "core.hooksPath=/dev/null",
                "-C",
            ])
            .arg(repo)
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_AUTHOR_NAME", "shadow")
            .env("GIT_AUTHOR_EMAIL", "shadow@example.invalid")
            .env("GIT_COMMITTER_NAME", "shadow")
            .env("GIT_COMMITTER_EMAIL", "shadow@example.invalid"),
    )
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Ticket {
    pr: u64,
    arrival: Option<u64>,
    head: String,
}

fn queue(path: &Path, at: u64) -> Result<Vec<Ticket>> {
    let order = fs::read_to_string(path.join("order"))?;
    let active = fs::read_to_string(path.join("active"))?;
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, line) in order.lines().enumerate() {
        let (id, end) = line.split_once(' ').ok_or("invalid order")?;
        let pr = id.parse::<u64>()?;
        let expires = end.parse::<u64>()?;
        if pr == 0 || !seen.insert(pr) {
            return Err("ambiguous order".into());
        }
        let arrival = if i == 0 && !active.is_empty() {
            match active
                .trim()
                .strip_prefix(&format!("{line} "))
                .ok_or("queue changing")?
            {
                "unknown" => None,
                t => Some(t.parse()?),
            }
        } else {
            Some(expires.checked_sub(1800).ok_or("invalid expiry")?)
        };
        if expires > at {
            rows.push(Ticket {
                pr,
                arrival,
                head: String::new(),
            });
        }
    }
    if order.is_empty() && !active.is_empty() {
        return Err("queue changing".into());
    }
    rows.truncate(WIDTH);
    Ok(rows)
}

// A release/reclaim can give the same PR several history rows. Associate
// only the row whose wait and GO duration recover this ticket's arrival.
fn wait_seconds(history: &str, ticket: &Ticket) -> Option<u64> {
    let arrival = ticket.arrival?;
    history.lines().rev().find_map(|line| {
        let mut fields = line.split('\t');
        let end = fields.next()?.parse::<u64>().ok()?;
        let pr = fields.next()?.parse::<u64>().ok()?;
        fields.next()?;
        let wait = fields.next()?.parse::<u64>().ok()?;
        let held = fields.next()?.parse::<u64>().ok()?;
        (pr == ticket.pr && end.checked_sub(held)?.checked_sub(wait)? == arrival).then_some(wait)
    })
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
struct Snapshot {
    base: String,
    tickets: Vec<Ticket>,
}

fn snapshot(repo: &Path, path: &Path, remote: &str) -> Result<Snapshot> {
    for _ in 0..3 {
        let mut tickets = queue(path, now()?)?;
        let names: Vec<_> = tickets
            .iter()
            .enumerate()
            .map(|(i, t)| format!("+refs/pull/{}/head:refs/train/slot-{i}", t.pr))
            .collect();
        let mut args = vec![
            "fetch",
            "--quiet",
            "--atomic",
            "--no-tags",
            "--no-recurse-submodules",
            remote,
            "+refs/heads/main:refs/train/main",
        ];
        args.extend(names.iter().map(String::as_str));
        git(repo, &args)?;
        if tickets != queue(path, now()?)? {
            continue;
        }
        let base = git(repo, &["rev-parse", "refs/train/main"])?;
        for (i, t) in tickets.iter_mut().enumerate() {
            t.head = git(repo, &["rev-parse", &format!("refs/train/slot-{i}")])?;
        }
        return Ok(Snapshot { base, tickets });
    }
    Err("queue changed during fetch".into())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Job {
    prefix: Snapshot,
    tree: String,
    predecessors: Vec<String>,
}
impl Job {
    fn ticket(&self) -> &Ticket {
        self.prefix.tickets.last().expect("nonempty prefix")
    }
}

fn plan(repo: &Path, snap: &Snapshot) -> Result<Vec<Job>> {
    let mut parent = snap.base.clone();
    let mut jobs: Vec<Job> = Vec::new();
    for (i, t) in snap.tickets.iter().enumerate() {
        let tree = match git(repo, &["merge-tree", "--write-tree", &parent, &t.head]) {
            Ok(tree) => tree,
            Err(e) => {
                eprintln!("#{} merge conflict or error: {e}; suffix blocked", t.pr);
                break;
            }
        };
        parent = git(
            repo,
            &[
                "commit-tree",
                &tree,
                "-p",
                &parent,
                "-p",
                &t.head,
                "-m",
                "shadow",
            ],
        )?;
        jobs.push(Job {
            predecessors: jobs.iter().map(|j| j.tree.clone()).collect(),
            tree,
            prefix: Snapshot {
                base: snap.base.clone(),
                tickets: snap.tickets[..=i].to_vec(),
            },
        });
    }
    Ok(jobs)
}

// Walk actual first parents. Synthetic commit IDs are never compared to GitHub IDs.
fn compare(repo: &Path, job: &Job, main: &str) -> Result<Option<bool>> {
    let log = git(
        repo,
        &[
            "log",
            "--first-parent",
            "--format=%H %T %P",
            &format!("{}..{main}", job.prefix.base),
        ],
    )?;
    let mut parent = job.prefix.base.as_str();
    let mut commits = log.lines().rev();
    for (i, ticket) in job.prefix.tickets.iter().enumerate() {
        let Some(line) = commits.next() else {
            return Ok(None);
        };
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() != 4 || fields[2] != parent || fields[3] != ticket.head {
            return Ok(Some(false));
        }
        parent = fields[0];
        if ticket == job.ticket() {
            return Ok(Some(fields[1] == job.tree));
        }
        if job.predecessors.get(i).map(String::as_str) != Some(fields[1]) {
            return Ok(Some(false));
        }
    }
    Err("empty prefix".into())
}

fn parallel<F>(jobs: &[Job], run: F) -> Vec<Result<String>>
where
    F: Fn(&Job, usize, &AtomicUsize) -> Result<String> + Sync,
{
    let stop = AtomicUsize::new(jobs.len());
    std::thread::scope(|scope| {
        let threads: Vec<_> = jobs
            .iter()
            .enumerate()
            .map(|(i, job)| {
                let (run, stop) = (&run, &stop);
                scope.spawn(move || {
                    let start = Instant::now();
                    let result = run(job, i, stop);
                    if result.is_err() {
                        stop.fetch_min(i, Ordering::SeqCst);
                    }
                    result.map(|s| format!("{s} {}ms", start.elapsed().as_millis()))
                })
            })
            .collect();
        threads
            .into_iter()
            .enumerate()
            .map(|(i, thread)| {
                let result = thread.join().expect("worker");
                if i > stop.load(Ordering::SeqCst) {
                    Err("invalidated by predecessor".into())
                } else {
                    result
                }
            })
            .collect()
    })
}

fn save(path: &Path, jobs: &[Job]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, serde_json::to_vec(jobs)?)?;
    fs::rename(tmp, path)?;
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [queue_dir, state, toolchain, seed] = args.as_slice() else {
        return Err("expected QUEUE PRIVATE_STATE RUST_SYSROOT PUBLIC_SEED".into());
    };
    #[cfg(unix)]
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let state = &state.join("dui-train-v1");
    #[cfg(not(unix))]
    fs::create_dir_all(state)?;
    #[cfg(unix)]
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(state)?;
    #[cfg(unix)]
    if state.is_symlink() || state.metadata()?.permissions().mode() & 0o077 != 0 {
        return Err("private state directory required".into());
    }
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(state.join("shadow.lock"))?;
    lock.try_lock()?;
    let repo = state.join("objects.git");
    fs::create_dir_all(&repo)?;
    git(&repo, &["init", "--quiet", "--bare"])?;
    let history = state.join("predictions.json");
    let mut pending: Vec<Job> = match fs::read(&history) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => vec![],
        Err(e) => return Err(e.into()),
    };
    let mut cache = None;
    for _ in 0..3 {
        let snap = snapshot(&repo, queue_dir, REMOTE)?;
        println!("shadow main={} entries={}", snap.base, snap.tickets.len());
        let jobs = plan(&repo, &snap)?;
        let timings = fs::read_to_string(queue_dir.join("history.tsv")).unwrap_or_default();
        for old in &pending {
            if let Some(hit) = compare(&repo, old, &snap.base)? {
                let wait = wait_seconds(&timings, old.ticket())
                    .map_or("unknown".into(), |s| s.to_string());
                println!(
                    "#{} actual_prefix_and_tree_match={hit} wait_s={wait} predicted={}",
                    old.ticket().pr,
                    old.tree
                );
            }
        }
        pending = jobs;
        save(&history, &pending)?;
        if snap.tickets.is_empty() {
            return Ok(());
        }
        for job in &pending {
            let t = job.ticket();
            let at = now()?;
            let wait = t
                .arrival
                .map_or("unknown".into(), |a| at.saturating_sub(a).to_string());
            println!("#{} head={} tree={} age_s={wait}", t.pr, t.head, job.tree);
        }
        if cache.is_none() {
            cache = Some(runner::Cache::new(state, toolchain, seed)?)
        }
        let cache = cache.as_ref().ok_or("missing cache")?;
        let results = parallel(&pending, |job, i, stop| cache.run(&repo, job, i, stop));
        cache.prune()?;
        if snapshot(&repo, queue_dir, REMOTE)? != snap {
            eprintln!("stale snapshot; discarding and replanning");
            continue;
        }
        let mut ok = pending.len() == snap.tickets.len();
        for (job, result) in pending.iter().zip(results) {
            println!("#{} advisory={result:?}", job.ticket().pr);
            ok &= result.is_ok();
        }
        if !ok {
            return Err("incomplete shadow checks".into());
        }
        return Ok(());
    }
    Err("unstable queue; retry from current inputs".into())
}
