//! The browser and the drawing programs of a picture comparison.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

#[cfg(test)]
mod tests;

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
