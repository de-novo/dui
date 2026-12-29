//! Explicit picture comparison only. Both renderers consume the same ordered models.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

#[cfg(test)]
mod tests;

pub fn job_list(
    out: &Path,
    side: &str,
    names: &[String],
    width: &str,
    height: &str,
) -> io::Result<PathBuf> {
    let dir = out.join(side);
    fs::create_dir_all(&dir)?;
    let list = out.join(format!("{side}.tsv"));
    let mut lines = Vec::with_capacity(names.len());
    for name in names {
        let model = out.join("models").join(name);
        let image = dir.join(format!("{name}.png"));
        let field = |path: &Path| {
            path.to_str()
                .filter(|s| !s.contains(['\t', '\r', '\n']))
                .map(str::to_owned)
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "invalid picture TSV path")
                })
        };
        lines.push(format!(
            "{}\t{}\t{width}\t{height}",
            field(&model)?,
            field(&image)?
        ));
    }
    fs::write(&list, lines.join("\n"))?;
    Ok(list)
}

pub fn shares(list: &Path, parallelism: usize) -> io::Result<Vec<PathBuf>> {
    let contents = fs::read_to_string(list)?;
    let jobs: Vec<_> = contents.lines().filter(|line| !line.is_empty()).collect();
    let count = parallelism.saturating_sub(2).clamp(1, 4).min(jobs.len());
    (0..count)
        .map(|index| {
            let mut path = list.as_os_str().to_owned();
            path.push(format!(".{index}"));
            let lines = jobs
                .iter()
                .copied()
                .skip(index)
                .step_by(count)
                .collect::<Vec<_>>();
            fs::write(&path, lines.join("\n"))?;
            Ok(PathBuf::from(path))
        })
        .collect()
}

fn cached_chrome(home: &Path) -> Option<PathBuf> {
    let cache = home.join("Library/Caches/ms-playwright");
    fs::read_dir(cache)
        .ok()?
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("chromium_headless_shell-")
        })
        .flat_map(|entry| fs::read_dir(entry.path()).into_iter().flatten().flatten())
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("chrome"))
        .map(|entry| entry.path().join("chrome-headless-shell"))
        .filter(|path| path.is_file())
        .max()
}

pub fn browser() -> io::Result<PathBuf> {
    let cwd = env::current_dir()?;
    let configured = |key| {
        env::var_os(key)
            .filter(|p| !p.is_empty())
            .map(|p| cwd.join(p))
    };
    if let Some(path) = configured("DUI_CHROME") {
        if path.is_file() {
            return Ok(path);
        }
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("DUI_CHROME does not name a file: {}", path.display()),
        ));
    }
    let paths = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/usr/bin/google-chrome",
        "/usr/bin/google-chrome-stable",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
    ];
    env::home_dir()
        .and_then(|home| cached_chrome(&home))
        .or_else(|| configured("CHROME_PATH").filter(|path| path.is_file()))
        .or_else(|| {
            paths
                .into_iter()
                .map(PathBuf::from)
                .find(|path| path.is_file())
        })
        .or_else(|| {
            env::split_paths(&env::var_os("PATH")?)
                .map(|dir| cwd.join(dir).join("google-chrome"))
                .find(|path| path.is_file())
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Chrome not found, set DUI_CHROME"))
}

pub fn run(repo: &Path, command: &mut Command) -> io::Result<()> {
    let status = command
        .current_dir(repo)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .status()
        .map_err(|err| io::Error::new(err.kind(), format!("{command:?}: {err}")))?;
    if !status.success() {
        return Err(io::Error::other(format!(
            "{command:?} exited with {status}"
        )));
    }
    Ok(())
}

fn picture_command(repo: &Path, list: &Path, chrome: &Path) -> Command {
    let mut node = Command::new("node");
    node.arg(repo.join("adapters/render-web/dist/model-boxes.js"))
        .arg(list)
        .arg("--pictures")
        .env("DUI_CHROME", chrome);
    node
}

pub fn draw_in_chrome(repo: &Path, list: &Path, chrome: &Path) -> io::Result<()> {
    let build = Command::new("npm")
        .args(["--prefix", "adapters/render-web", "run", "build"])
        .current_dir(repo)
        .stdin(Stdio::null())
        .output()?;
    if !build.status.success() {
        return Err(io::Error::other(format!(
            "render-web build exited with {}\n{}{}",
            build.status,
            String::from_utf8_lossy(&build.stdout),
            String::from_utf8_lossy(&build.stderr)
        )));
    }
    run(repo, &mut picture_command(repo, list, chrome))
}

pub fn draw(
    repo: &Path,
    out: &Path,
    names: &[String],
    tool: &Path,
    width: &str,
    height: &str,
) -> Result<PathBuf, Box<dyn std::error::Error + Send + Sync>> {
    if names.is_empty() {
        return Err("no pictures selected".into());
    }
    let chrome = browser()?;
    let native = job_list(out, "dui", names, width, height)?;
    let web = job_list(out, "chrome", names, width, height)?;
    let lists = shares(
        &native,
        thread::available_parallelism().map_or(1, usize::from),
    )?;
    thread::scope(|scope| {
        let mut workers = Vec::new();
        for list in lists {
            workers.push(scope.spawn(move || run(repo, Command::new(tool).arg(list))));
        }
        workers.push(scope.spawn(|| draw_in_chrome(repo, &web, &chrome)));
        let mut result = Ok(());
        for worker in workers {
            let finished = worker
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("picture worker panicked")));
            result = result.and(finished);
        }
        result
    })?;
    Ok(chrome)
}
