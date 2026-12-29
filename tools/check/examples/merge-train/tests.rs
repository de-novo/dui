use super::*;
use tempfile::tempdir;

fn commit(repo: &Path, file: &str, value: &str) -> Result<String> {
    fs::write(repo.join(file), value)?;
    git(repo, &["add", file])?;
    git(repo, &["commit", "-qm", value])?;
    git(repo, &["rev-parse", "HEAD"])
}

#[test]
fn replay_fifo_and_reconcile_real_merges() -> Result<()> {
    let dir = tempdir()?;
    let repo = dir.path();
    git(repo, &["init", "-qb", "main"])?;
    let base = commit(repo, "shared", "zero")?;
    git(repo, &["checkout", "-qb", "a"])?;
    let first = commit(repo, "shared", "one")?;
    git(repo, &["checkout", "-qb", "b", &base])?;
    let second = commit(repo, "file", "two")?;
    let conflict = commit(repo, "shared", "three")?;
    git(repo, &["update-ref", "refs/pull/1/head", &first])?;
    git(repo, &["update-ref", "refs/pull/2/head", &second])?;
    let state = tempdir()?;
    git(state.path(), &["init", "--bare"])?;
    let queue = tempdir()?;
    let at = now()?;
    let order = queue.path().join("order");
    let active = queue.path().join("active");
    fs::write(&order, format!("1 {}\n2 {}\n", at + 600, at + 1800))?;
    fs::write(&active, format!("1 {} unknown\n", at + 600))?;
    let remote = repo.to_str().ok_or("path")?;
    let read = || snapshot(state.path(), queue.path(), remote);
    let snap = read()?;
    assert_eq!(snap, read()?);
    assert_eq!(snap.base, base);
    assert_eq!(snap.tickets[0].arrival, None);
    assert_eq!(snap.tickets[1].arrival, Some(at));
    assert_eq!(queue_rows(&queue, at + 601)?, vec![2]);
    let jobs = plan(state.path(), &snap)?;
    assert_eq!(jobs.len(), 2);
    assert_ne!(jobs[0].tree, jobs[1].tree);
    assert_eq!(compare(state.path(), &jobs[0], &base)?, None);
    let path = state.path().join("restart.json");
    save(&path, &jobs)?;
    let restored: Vec<Job> = serde_json::from_slice(&fs::read(path)?)?;
    git(repo, &["update-ref", "refs/pull/2/head", &conflict])?;
    let changed = read()?;
    assert_ne!(snap, changed);
    assert_eq!(plan(state.path(), &changed)?.len(), 1);
    git(repo, &["update-ref", "refs/pull/2/head", &second])?;
    fs::write(&active, "")?;
    fs::write(&order, format!("2 {}\n1 {}\n", at + 1800, at + 1801))?;
    let reordered = read()?;
    assert_ne!(reordered, snap);
    assert_ne!(plan(state.path(), &reordered)?[0].tree, jobs[0].tree);
    git(repo, &["checkout", "-q", "main"])?;
    git(repo, &["merge", "--no-ff", "-qm", "first", &first])?;
    let advanced = read()?;
    assert_ne!(advanced.base, snap.base);
    assert_eq!(
        compare(state.path(), &restored[0], &advanced.base)?,
        Some(true)
    );
    assert_eq!(compare(state.path(), &restored[1], &advanced.base)?, None);
    git(repo, &["merge", "--no-ff", "-qm", "second", &second])?;
    let end = read()?;
    assert_eq!(compare(state.path(), &restored[1], &end.base)?, Some(true));
    let mut stale = restored[1].clone();
    stale.prefix.tickets[1].head = conflict;
    assert_eq!(compare(state.path(), &stale, &end.base)?, Some(false));
    let mut wrong_parent = restored[1].clone();
    wrong_parent.predecessors[0] = jobs[1].tree.clone();
    assert_eq!(
        compare(state.path(), &wrong_parent, &end.base)?,
        Some(false)
    );
    let mut wrong = restored[1].clone();
    wrong.tree = jobs[0].tree.clone();
    assert_eq!(compare(state.path(), &wrong, &end.base)?, Some(false));
    let unrelated = git(
        repo,
        &["commit-tree", &jobs[0].tree, "-p", &base, "-m", "external"],
    )?;
    assert_eq!(compare(repo, &jobs[0], &unrelated)?, Some(false));
    fs::write(&order, format!("1 {}\n1 {}\n", at + 1800, at + 1800))?;
    assert!(read().is_err());
    Ok(())
}

fn queue_rows(dir: &tempfile::TempDir, at: u64) -> Result<Vec<u64>> {
    Ok(queue(dir.path(), at)?.iter().map(|e| e.pr).collect())
}

#[test]
fn parallel_failure_invalidates_even_completed_successors() {
    let barrier = std::sync::Barrier::new(WIDTH);
    let jobs = vec![
        Job {
            predecessors: vec![],
            tree: String::new(),
            prefix: Snapshot {
                base: String::new(),
                tickets: vec![]
            }
        };
        WIDTH
    ];
    let results = parallel(&jobs, |_, i, _| {
        barrier.wait();
        if i == 1 {
            Err("failed".into())
        } else {
            Ok("ok".into())
        }
    });
    assert!(results[0].is_ok());
    assert!(results[1..].iter().all(Result::is_err));
}

#[test]
#[ignore = "requires a public seed, Linux bubblewrap, Node and Rust including wasm32"]
fn cold_warm_public_merge() -> Result<()> {
    let root = tempdir()?;
    let repo = root.path().join("repo");
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    git(
        root.path(),
        &[
            "clone",
            "--bare",
            "--shared",
            source.to_str().ok_or("path")?,
            "repo",
        ],
    )?;
    let rev = env::var("TRAIN_TEST_MERGE")?;
    let merge = git(&repo, &["rev-parse", "--verify", &rev])?;
    let base = git(&repo, &["rev-parse", &format!("{merge}^1")])?;
    let head = git(&repo, &["rev-parse", &format!("{merge}^2")])?;
    let snap = Snapshot {
        base,
        tickets: vec![Ticket {
            pr: 1,
            arrival: None,
            head,
        }],
    };
    let jobs = plan(&repo, &snap)?;
    assert_eq!(jobs.len(), 1);
    assert_eq!(compare(&repo, &jobs[0], &merge)?, Some(true));
    let rust = PathBuf::from(output(Command::new("rustc").args(["--print", "sysroot"]))?);
    let seed = PathBuf::from(env::var("TRAIN_TEST_SEED")?);
    for warm in [false, true] {
        let cache = runner::Cache::new(root.path(), &rust, &seed)?;
        let start = Instant::now();
        let result = cache.run(&repo, &jobs[0], 0, &AtomicUsize::new(1));
        let log = fs::read_to_string(root.path().join("scratch/slot-0.log"))?;
        println!("elapsed={:?} {result:?}\n{log}", start.elapsed());
        assert!(result?.contains(&format!("build_hit={warm}")));
        assert!(log.contains("test result: ok."));
    }
    Ok(())
}

#[test]
fn wait_belongs_to_one_claim() {
    let history = "end_epoch\tpr\treason\twait_seconds\tgo_seconds\n200\t2\treleased\t60\t40\n300\t2\treleased\t0\t50\n";
    let mut t = Ticket {
        pr: 2,
        arrival: Some(100),
        head: String::new(),
    };
    assert_eq!(wait_seconds(history, &t), Some(60));
    t.arrival = Some(250);
    assert_eq!(wait_seconds(history, &t), Some(0));
    t.arrival = None;
    assert_eq!(wait_seconds(history, &t), None);
}
