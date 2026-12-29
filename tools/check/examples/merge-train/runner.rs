use super::*;
use sha2::{Digest, Sha256};
use std::{process::Stdio, time::Duration};

const LIMIT: u64 = 4 * 1024 * 1024 * 1024;
const TTL: u64 = 86400;

// Hash names, mode and contents without following links left by build scripts.
fn digest(path: &Path) -> Result<(String, u64)> {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    fn visit(root: &Path, path: &Path, h: &mut Sha256, size: &mut u64) -> Result<()> {
        let meta = path.symlink_metadata()?;
        let name = path.strip_prefix(root)?.as_os_str().as_encoded_bytes();
        h.update(name.len().to_le_bytes());
        h.update(name);
        #[cfg(unix)]
        h.update(meta.mode().to_le_bytes());
        if meta.is_dir() {
            let mut items = fs::read_dir(path)?.collect::<io::Result<Vec<_>>>()?;
            items.sort_by_key(|e| e.file_name());
            for item in items {
                visit(root, &item.path(), h, size)?
            }
        } else if meta.is_file() {
            *size += meta.len();
            if *size > LIMIT {
                return Err("oversized cache".into());
            }
            h.update(meta.len().to_le_bytes());
            io::copy(&mut fs::File::open(path)?, h)?;
        } else {
            return Err("unsafe cache entry".into());
        }
        Ok(())
    }
    let mut h = Sha256::new();
    let mut size = 0;
    visit(path, path, &mut h, &mut size)?;
    Ok((format!("{:x}", h.finalize()), size))
}

fn remove(path: &Path) -> Result<()> {
    if path.is_symlink() || path.is_file() {
        fs::remove_file(path)?
    } else if path.exists() {
        fs::remove_dir_all(path)?
    }
    Ok(())
}

// The operator supplies only public registry data. No home, auth file,
// installed package tree or build output enters this read-only mirror.
fn restore_downloads(seed: &Path, dest: &Path) -> Result<(String, bool)> {
    let mut identity = String::new();
    let mut hit = true;
    fs::create_dir_all(dest)?;
    for name in ["cache", "index", "_cacache"] {
        let source = seed.join(name);
        let path = dest.join(name);
        let expected = digest(&source)?;
        identity.push_str(&expected.0);
        if digest(&path).ok().as_ref() != Some(&expected) {
            hit = false;
            remove(&path)?;
            output(
                Command::new("cp")
                    .args(["-a", "--reflink=auto", "--"])
                    .arg(source)
                    .arg(&path),
            )?;
            if digest(&path)? != expected {
                return Err("unstable public seed".into());
            }
        }
    }
    Ok((identity, hit))
}

// Cargo uses source mtimes. The key already pins the full tree, so give a
// fresh checkout stable input times without trusting any PR timestamps.
fn normalize(path: &Path) -> Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            normalize(&entry.path())?
        } else if kind.is_file() {
            fs::File::open(entry.path())?.set_modified(UNIX_EPOCH + Duration::from_secs(1))?
        }
    }
    Ok(())
}

pub(super) struct Cache {
    root: PathBuf,
    work: PathBuf,
    rust: PathBuf,
    seed: PathBuf,
    downloads: PathBuf,
    config: String,
}

impl Cache {
    pub(super) fn new(state: &Path, rust: &Path, seed: &Path) -> Result<Self> {
        let root = state.join("builds");
        let work = state.join("scratch");
        remove(&work)?;
        fs::create_dir_all(&work)?;
        fs::create_dir_all(&root)?;
        let rust = rust.canonicalize()?;
        let seed = seed.canonicalize()?;
        let mut h = Sha256::new();
        for tool in ["rustc", "cargo"] {
            h.update(output(
                Command::new(rust.join("bin").join(tool)).arg("-Vv"),
            )?);
        }
        h.update(output(Command::new("uname").arg("-srm"))?);
        h.update(output(Command::new("cc").arg("-v").arg("-dumpversion"))?);
        h.update(output(Command::new("node").arg("-v"))?);
        h.update(fs::read(seed.join("npm/package.json"))?);
        h.update(include_bytes!("runner.rs"));
        h.update(include_bytes!("main.rs"));
        let downloads = state.join("downloads");
        let (identity, hit) = restore_downloads(&seed, &downloads)?;
        println!("download_hit={hit}");
        h.update(identity);
        let cache = Self {
            root,
            work,
            rust,
            seed,
            downloads,
            config: format!("{:x}", h.finalize()),
        };
        cache.prune()?;
        Ok(cache)
    }

    pub(super) fn prune(&self) -> Result<()> {
        let mut entries = vec![];
        for entry in fs::read_dir(&self.root)? {
            let path = entry?.path();
            let stamp = path.join("seal");
            if !stamp.is_file() {
                remove(&path)?;
                continue;
            }
            entries.push((stamp.metadata()?.modified()?, path));
        }
        entries.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        let mut total = 0;
        for (time, path) in entries {
            if time.elapsed().map_or(true, |age| age.as_secs() > TTL)
                || !digest(&path.join("target")).is_ok_and(|(_, size)| {
                    total += size;
                    total <= LIMIT
                })
            {
                remove(&path)?;
            }
        }
        Ok(())
    }

    fn key(&self, job: &Job) -> Result<PathBuf> {
        let mut hash = Sha256::new();
        hash.update(self.config.as_bytes());
        // Tree covers both lockfiles, manifests, build settings and all sources.
        hash.update(serde_json::to_vec(job)?);
        Ok(self.root.join(format!("{:x}", hash.finalize())))
    }

    fn command(&self, source: &Path, target: &Path) -> Command {
        let mut cmd = Command::new("bwrap");
        cmd.env_clear()
            .args([
                "--die-with-parent",
                "--unshare-all",
                "--new-session",
                "--cap-drop",
                "ALL",
                "--ro-bind",
                "/usr",
                "/usr",
                "--symlink",
                "usr/bin",
                "/bin",
                "--ro-bind",
                "/lib",
                "/lib",
                "--ro-bind-try",
                "/lib64",
                "/lib64",
                "--proc",
                "/proc",
                "--dev",
                "/dev",
                "--tmpfs",
                "/tmp",
                "--dir",
                "/home",
                "--setenv",
                "HOME",
                "/home",
                "--setenv",
                "PATH",
                "/rust/bin:/usr/bin",
                "--setenv",
                "CARGO_HOME",
                "/cargo",
                "--setenv",
                "CARGO_TARGET_DIR",
                "/target",
                "--setenv",
                "CARGO_BUILD_BUILD_DIR",
                "/target",
                "--setenv",
                "CARGO_PROFILE_TEST_DEBUG",
                "0",
                "--setenv",
                "CARGO_INCREMENTAL",
                "0",
                "--ro-bind",
            ])
            .arg(&self.rust)
            .arg("/rust")
            .arg("--ro-bind")
            .arg(self.downloads.join("cache"))
            .arg("/cargo/registry/cache")
            .arg("--ro-bind")
            .arg(self.downloads.join("index"))
            .arg("/cargo/registry/index")
            .arg("--ro-bind")
            .arg(self.downloads.join("_cacache"))
            .arg("/npm-cache/_cacache")
            .arg("--ro-bind")
            .arg(self.seed.join("npm"))
            .arg("/npm")
            .arg("--bind")
            .arg(source)
            .arg("/src")
            .arg("--bind")
            .arg(target)
            .args([
                "/target",
                "--chdir",
                "/src",
                "--",
                "prlimit",
                "--fsize=1073741824",
                "--core=0",
                "--",
            ]);
        cmd
    }

    pub(super) fn run(
        &self,
        repo: &Path,
        job: &Job,
        i: usize,
        stop: &AtomicUsize,
    ) -> Result<String> {
        let dir = self.key(job)?;
        let target = dir.join("target");
        let seal = dir.join("seal");
        let warm = valid(&dir);
        let scratch = tempfile::tempdir_in(&self.work)?;
        let source = scratch.path().join("src");
        fs::create_dir(&source)?;
        let index = scratch.path().join("index");
        let checkout = || -> Result<()> {
            for args in [
                vec!["read-tree", &job.tree],
                vec!["checkout-index", "--all"],
            ] {
                output(
                    Command::new("timeout")
                        .args(["90", "git", "-C"])
                        .arg(repo)
                        .env("GIT_INDEX_FILE", &index)
                        .env("GIT_WORK_TREE", &source)
                        .env("GIT_CONFIG_GLOBAL", "/dev/null")
                        .env("GIT_CONFIG_NOSYSTEM", "1")
                        .args(args),
                )?;
            }
            normalize(&source)
        };
        checkout()?;
        let log = fs::File::create(self.work.join(format!("slot-{i}.log")))?;
        for hit in [warm, false] {
            if !hit {
                remove(&dir)?;
                fs::create_dir_all(&target)?;
            } else {
                fs::remove_file(&seal)?
            }
            let result = (|| -> Result<()> {
                for args in [
                    &[
                        "node",
                        "/npm/bin/npm-cli.js",
                        "ci",
                        "--offline",
                        "--ignore-scripts",
                        "--no-audit",
                        "--no-fund",
                        "--cache=/npm-cache",
                    ][..],
                    // Mirror build:native-map with a frozen, bounded Cargo invocation.
                    &[
                        "node",
                        "node_modules/typescript/bin/tsc",
                        "--project",
                        "scripts/platforms",
                    ],
                    &[
                        "cargo",
                        "build",
                        "--frozen",
                        "-j2",
                        "--release",
                        "-p",
                        "dui-native-map",
                        "--example",
                        "native-map-tools",
                        "--example",
                        "look-tools",
                        "--target",
                        "wasm32-unknown-unknown",
                    ],
                    &[
                        "cargo",
                        "test",
                        "--frozen",
                        "-j2",
                        "-p",
                        "dui-native-map",
                        "--example",
                        "native-map-tools",
                        "--quiet",
                    ],
                ] {
                    execute(
                        self.command(&source, &target)
                            .args(args)
                            .stdout(log.try_clone()?)
                            .stderr(log.try_clone()?),
                        i,
                        stop,
                        Duration::from_secs(480),
                    )?;
                }
                Ok(())
            })();
            match result {
                Ok(()) => {
                    if let Ok((hash, _)) = digest(&target) {
                        fs::write(&seal, hash)?
                    } else {
                        remove(&dir)?
                    }
                    return Ok(format!("npm=offline cargo=frozen build_hit={hit}"));
                }
                Err(e) => {
                    remove(&dir)?;
                    if !hit || stop.load(Ordering::SeqCst) < i {
                        return Err(e);
                    }
                    eprintln!("warm run failed; retrying clean");
                    // Never allow a warm build to alter the clean retry's inputs.
                    remove(&source)?;
                    fs::create_dir(&source)?;
                    checkout()?;
                }
            }
        }
        Err("no attempt".into())
    }
}

fn valid(dir: &Path) -> bool {
    fs::read_to_string(dir.join("seal"))
        .is_ok_and(|seal| digest(&dir.join("target")).is_ok_and(|(hash, _)| hash == seal))
}

fn execute(cmd: &mut Command, i: usize, stop: &AtomicUsize, limit: Duration) -> Result<()> {
    let start = Instant::now();
    let mut child = cmd.stdin(Stdio::null()).spawn()?;
    loop {
        if stop.load(Ordering::SeqCst) < i || start.elapsed() >= limit {
            let _ = child.kill();
            child.wait()?;
            return Err("cancelled or timed out".into());
        }
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                return Err(format!("sandbox failed: {status}; see scratch/slot-{i}.log").into());
            }
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_downloads_recover_and_track_seed_changes() -> Result<()> {
        let seed = tempfile::tempdir()?;
        let mirror = tempfile::tempdir()?;
        for dir in ["index", "cache", "_cacache"] {
            let path = seed.path().join(dir);
            fs::create_dir(&path)?;
            fs::write(path.join("package"), b"public")?;
        }
        let restore = || restore_downloads(seed.path(), mirror.path());
        let (key, hit) = restore()?;
        assert!(!hit);
        assert_eq!(restore()?, (key.clone(), true));
        fs::write(mirror.path().join("cache/package"), b"broken")?;
        assert_eq!(restore()?, (key.clone(), false));
        assert_eq!(fs::read(mirror.path().join("cache/package"))?, b"public");
        fs::write(seed.path().join("_cacache/package"), b"changed")?;
        assert_ne!(restore()?.0, key);
        Ok(())
    }

    #[test]
    fn build_seal_scope_corruption_and_restart() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().to_owned();
        let mut cache = Cache {
            root: path.clone(),
            work: path.clone(),
            seed: path.clone(),
            downloads: path.clone(),
            rust: path,
            config: "linux-x64".into(),
        };
        let mut job = Job {
            predecessors: vec![],
            tree: "tree".into(),
            prefix: Snapshot {
                base: "base".into(),
                tickets: vec![Ticket {
                    pr: 1,
                    arrival: None,
                    head: "head".into(),
                }],
            },
        };
        let dir = cache.key(&job)?;
        let target = dir.join("target");
        fs::create_dir_all(&target)?;
        let file = target.join("rlib");
        fs::write(&file, b"good")?;
        assert!(!valid(&dir));
        fs::write(dir.join("seal"), digest(&target)?.0)?;
        assert!(valid(&dir));
        fs::write(&file, b"evil")?;
        assert!(!valid(&dir));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&file, target.join("link"))?;
            assert!(digest(&target).is_err());
            fs::remove_file(target.join("link"))?;
        }
        for changed in ["base", "pr", "head", "tree", "config"] {
            let mut other = job.clone();
            match changed {
                "base" => other.prefix.base.push('a'),
                "pr" => other.prefix.tickets[0].pr += 1,
                "head" => other.prefix.tickets[0].head.push('b'),
                "tree" => other.tree.push('c'),
                _ => cache.config.push('d'),
            }
            assert_ne!(dir, cache.key(&other)?);
        }
        job.tree.push('z');
        let interrupted = cache.key(&job)?;
        fs::create_dir(&interrupted)?;
        fs::File::open(dir.join("seal"))?.set_modified(UNIX_EPOCH)?;
        cache.prune()?;
        assert!(!dir.exists() && !interrupted.exists());
        Ok(())
    }

    #[test]
    fn fake_worker_failure_timeout_and_cancel() -> Result<()> {
        let stop = AtomicUsize::new(1);
        let limit = Duration::from_secs(3);
        execute(&mut Command::new("true"), 0, &stop, limit)?;
        assert!(execute(&mut Command::new("false"), 0, &stop, limit).is_err());
        assert!(execute(Command::new("sleep").arg("10"), 0, &stop, Duration::ZERO).is_err());
        assert!(execute(Command::new("sleep").arg("10"), 2, &stop, limit).is_err());
        Ok(())
    }
}
