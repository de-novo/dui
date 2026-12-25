//! Sets up what a plan needs from nothing: a copy of the app, its local server, a map of its
//! screens and a dui that follows the server. All of it ends with the check.

use crate::plan::{Fresh, Plan};
use serde_json::Value;
use std::{
    env,
    error::Error,
    fs::{self, File},
    io,
    net::{TcpListener, TcpStream},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{self, Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// How long a server may take until it listens.
const START: Duration = Duration::from_secs(60);

/// Processes with everything that they started, and the folder they work in.
pub struct Started {
    groups: Vec<Child>,
    folder: PathBuf,
}

impl Drop for Started {
    fn drop(&mut self) {
        for child in self.groups.iter_mut().rev() {
            // The group has the number of the process that leads it.
            let group = format!("-{}", child.id());
            let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
            let _ = child.wait();
        }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Started {
    fn empty(name: &str) -> io::Result<Self> {
        let folder = env::temp_dir().join(format!("dui-{name}-{}", process::id()));
        fs::create_dir(&folder)?;
        Ok(Self {
            groups: Vec::new(),
            folder: folder.canonicalize()?,
        })
    }

    /// No map, no build and no developer server. Only the verifier opens a browser.
    pub fn cold(dui: &Path, app: &Path, plan: &mut Plan) -> Result<Self, Box<dyn Error>> {
        let cold = plan.cold.as_mut().ok_or("plan has no cold expectations")?;
        let mut started = Self::empty("cold")?;
        let copy = started.folder.join("app");
        copy_folder(&app.canonicalize()?, &copy)?;
        // A plan may never remove a path outside the copy, even via a symlink.
        let name = Path::new(&cold.build);
        if name.file_name() != Some(name.as_os_str()) || name == Path::new(".git") {
            return Err("expected a single build directory name".into());
        }
        let build = copy.join(name);
        if build.try_exists()? {
            fs::remove_dir_all(build)?;
        }
        let [port, ..] = free_ports()?;
        let home = format!("HOME={}", started.home("home")?.display());
        let dui = dui.canonicalize()?.display().to_string();
        let args = [
            "env",
            &home,
            &dui,
            "open",
            "--no-open",
            "--port",
            &port.to_string(),
        ]
        .map(str::to_owned);
        cold.started = Some(Instant::now());
        started.run(&args, &copy, "dui", port)?;
        plan.viewer = format!("http://127.0.0.1:{port}");
        plan.app = copy;
        Ok(started)
    }

    /// The test starts the developer's server only after the map has painted.
    pub fn late_server(plan: &Plan) -> Result<Self, Box<dyn Error>> {
        if plan.cold.as_ref().and_then(|cold| cold.started).is_none() {
            return Err("no disposable cold session".into());
        }
        let mut started = Self::empty("late-server")?;
        let [port, ..] = free_ports()?;
        let server: Vec<_> = plan
            .server
            .iter()
            .map(|word| word.replace("{port}", &port.to_string()))
            .collect();
        started.run(&server, &plan.app, "server", port)?;
        Ok(started)
    }

    /// Copies `app`, starts everything, and writes the addresses into the plan.
    pub fn new(
        dui: &Path,
        app: &Path,
        plan: &mut Plan,
        seen: bool,
    ) -> Result<Self, Box<dyn Error>> {
        let mut started = Self::empty("live-check")?;
        let dui = dui.canonicalize()?;
        let copy = started.folder.join("app");
        copy_folder(app, &copy)?;
        let [port, viewer, fresh] = free_ports()?;
        let fill = |word: &String| word.replace("{port}", &port.to_string());
        let server: Vec<_> = plan.server.iter().map(fill).collect();
        started.run(&server, &copy, "server", port)?;
        let viewer_files = started.folder.join("viewer");
        if seen {
            let web = PathBuf::from(
                env::var_os("DUI_GPUI_WEB_DIR").ok_or("set DUI_GPUI_WEB_DIR to the web build")?,
            )
            .canonicalize()?;
            std::os::unix::fs::symlink(web, viewer_files)?;
        } else {
            // Only delivery checks can run with an empty viewer.
            fs::create_dir(&viewer_files)?;
            fs::write(viewer_files.join("index.html"), "<!doctype html>")?;
            fs::write(viewer_files.join("viewer.wasm"), "")?;
        }
        let run = started.map(&dui, &copy, plan)?;
        let origin = format!("http://localhost:{port}");
        let follow = started.follow(&dui, &run, &origin, (viewer, "home"))?;
        started.run(&follow, &copy, "dui", viewer)?;
        if let Some(Fresh {
            command, viewer, ..
        }) = &mut plan.fresh
        {
            *command = started.follow(&dui, &run, &origin, (fresh, "fresh-home"))?;
            *viewer = format!("http://127.0.0.1:{fresh}");
        }
        plan.viewer = format!("http://127.0.0.1:{viewer}");
        plan.app = copy;
        Ok(started)
    }

    /// The command of a dui that follows the server, with a home of its own.
    fn follow(
        &self,
        dui: &Path,
        run: &str,
        origin: &str,
        own: (u16, &str),
    ) -> io::Result<Vec<String>> {
        let (port, home) = own;
        let home = format!("HOME={}", self.home(home)?.display());
        let (dui, port) = (dui.display().to_string(), port.to_string());
        let web = format!("DUI_GPUI_WEB_DIR={}", self.folder.join("viewer").display());
        let words = [
            "env", &home, &web, &dui, "serve", run, "--port", &port, "--server", origin,
        ];
        Ok(words.map(str::to_owned).to_vec())
    }

    /// A home for a dui, so that it neither finds nor leaves anything in the user's own.
    fn home(&self, name: &str) -> io::Result<PathBuf> {
        let home = self.folder.join(name);
        fs::create_dir_all(&home)?;
        Ok(home)
    }

    /// Maps the screens of the app from its source; the folder of the run.
    fn map(&self, dui: &Path, app: &Path, plan: &Plan) -> Result<String, Box<dyn Error>> {
        let answer = Command::new(dui)
            .arg("map")
            .arg(app)
            .args(&plan.map)
            .env("HOME", self.home("home")?)
            .stdin(Stdio::null())
            .stderr(File::create(self.folder.join("map.log"))?)
            .output()?;
        let said = String::from_utf8_lossy(&answer.stdout);
        let run = serde_json::from_str::<Value>(&said)
            .ok()
            .and_then(|said| said["output"].as_str().map(str::to_owned));
        run.ok_or_else(|| {
            let log = fs::read_to_string(self.folder.join("map.log")).unwrap_or_default();
            format!("dui map made no run: {said}{log}").into()
        })
    }

    /// Starts a command in a group of its own and waits until it listens at `port`.
    fn run(
        &mut self,
        command: &[String],
        folder: &Path,
        name: &str,
        port: u16,
    ) -> Result<(), Box<dyn Error>> {
        let (program, arguments) = command.split_first().ok_or("the plan names no server")?;
        let log = self.folder.join(format!("{name}.log"));
        let file = File::create(&log)?;
        let child = Command::new(program)
            .args(arguments)
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(file.try_clone()?)
            .stderr(file)
            .process_group(0)
            .spawn()?;
        self.groups.push(child);
        let since = Instant::now();
        while TcpStream::connect(("localhost", port)).is_err() {
            let ended = self.groups.last_mut().map(Child::try_wait).transpose()?;
            if since.elapsed() > START || ended.flatten().is_some() {
                let said = fs::read_to_string(&log)?;
                return Err(format!("the {name} does not listen: {said}").into());
            }
            thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    }
}

/// `cp` knows how to share the blocks of a file on macOS, which a copy of all packages needs.
fn copy_folder(from: &Path, to: &Path) -> Result<(), Box<dyn Error>> {
    let how = if cfg!(target_os = "macos") {
        "-cRp"
    } else {
        "-Rp"
    };
    let copied = Command::new("cp").arg(how).arg(from).arg(to).status()?;
    if copied.success() {
        Ok(())
    } else {
        Err(format!("{} was not copied", from.display()).into())
    }
}

/// All are held at once, so that they differ.
fn free_ports() -> Result<[u16; 3], Box<dyn Error>> {
    let held = [
        TcpListener::bind(("127.0.0.1", 0))?,
        TcpListener::bind(("127.0.0.1", 0))?,
        TcpListener::bind(("127.0.0.1", 0))?,
    ];
    let [one, two, three] = &held;
    Ok([one, two, three].map(|held| held.local_addr().map(|address| address.port()).unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::Started;
    use crate::plan::Plan;
    use std::{
        env, error::Error, fs, os::unix::fs::PermissionsExt, path::Path, process, process::Command,
    };

    /// Stands in for dui: it leaves a file in its home and names it as its run.
    const LEAVES_A_MAP: &str = r#"#!/bin/sh
mkdir -p "$HOME/.dui/projects" && touch "$HOME/.dui/projects/$1"
printf '{"output":"%s"}' "$HOME/.dui/projects/$1"
"#;

    #[test]
    fn every_dui_has_a_home_that_goes_with_the_check() -> Result<(), Box<dyn Error>> {
        let folder = env::temp_dir().join(format!("dui-live-check-home-{}", process::id()));
        fs::create_dir(&folder)?;
        let started = Started {
            groups: Vec::new(),
            folder: folder.clone(),
        };
        let dui = folder.join("dui");
        fs::write(&dui, LEAVES_A_MAP)?;
        fs::set_permissions(&dui, fs::Permissions::from_mode(0o700))?;
        let plan: Plan = serde_json::from_str(include_str!("../plans/shadcn-admin.json"))?;
        let run = started.map(&dui, &folder, &plan)?;
        assert!(Path::new(&run).starts_with(folder.join("home")), "{run}");
        for home in ["home", "fresh-home"] {
            let follow = started.follow(&dui, &run, "http://localhost:1", (1, home))?;
            let said = Command::new(&follow[0]).args(&follow[1..]).output()?;
            assert!(said.status.success());
            assert!(folder.join(home).join(".dui/projects/serve").is_file());
        }
        drop(started);
        assert!(!folder.exists());
        Ok(())
    }
}
