//! Measure an open map while its app is saved every few seconds: how long until each screen has a
//! picture, and how long until a save shows. With `DUI_SAVE_FILM` the same run is recorded
//! instead, because taking pictures of the window slows down what is measured.
use super::*;
use crate::{loopback, served_page::server_at};
use std::{collections::BTreeSet, process::Command};

pub(super) const EVERY: Duration = Duration::from_secs(3);
/// A map that is not full by then is reported as such.
const MOST: Duration = Duration::from_secs(90);
/// So many saves are measured after the map is full.
const AFTERWARDS: usize = 8;
pub(super) const SCREENS: usize = 29;
pub(super) const SHOWN: &str = "route:/";
pub(super) const MARK: &str = "Dashboard, save ";
pub(super) const TITLE: &str = "tracking-tight'>Dashboard</h1>";

/// The newest save that a picture shows.
pub(super) fn save_in(model: &[u8]) -> Option<usize> {
    let model = String::from_utf8_lossy(model);
    let marks = model.split(MARK).skip(1).filter_map(|rest| {
        let end = rest.find(|c: char| !c.is_ascii_digit())?;
        rest[..end].parse().ok()
    });
    marks.max()
}

struct Save {
    at: Instant,
    /// The map was not full yet.
    filling: bool,
    shown_ms: Option<u128>,
}

fn summary<'a>(saves: impl Iterator<Item = &'a Save>) -> Value {
    let all: Vec<_> = saves.map(|save| save.shown_ms).collect();
    let mut times: Vec<_> = all.iter().copied().flatten().collect();
    times.sort_unstable();
    let at = |percent: usize| {
        let last = times.len().checked_sub(1)?;
        times.get(last * percent / 100).copied()
    };
    json!({
        "saves": all.len(), "neverShown": all.len() - times.len(),
        "medianMs": at(50), "p95Ms": at(95), "mostMs": times.last(), "ms": times,
    })
}

pub(super) fn film(dir: &Path, frames: &[Value]) -> Result<()> {
    let ms = |frame: &Value| frame["ms"].as_f64().unwrap_or_default();
    let mut list = String::new();
    for (at, frame) in frames.iter().enumerate() {
        let next = frames.get(at + 1).map_or(ms(frame) + 1000., ms);
        let name = frame["name"].as_str().ok_or("frame name")?;
        let seconds = (next - ms(frame)) / 1000.;
        list.push_str(&format!("file '{name}'\nduration {seconds:.3}\n"));
    }
    let last = frames.last().ok_or("no frames")?["name"]
        .as_str()
        .ok_or("frame name")?;
    list.push_str(&format!("file '{last}'\n"));
    fs::write(dir.join("frames.txt"), list)?;
    let made = Command::new("ffmpeg")
        .current_dir(dir)
        .args([
            "-nostdin",
            "-y",
            "-loglevel",
            "error",
            "-f",
            "concat",
            "-i",
            "frames.txt",
        ])
        .args([
            "-vf",
            "fps=10,format=yuv420p",
            "-c:v",
            "libx264",
            "-crf",
            "26",
        ])
        .args(["-movflags", "+faststart", "saves.mp4"])
        .status()?;
    if !made.success() {
        return Err("ffmpeg failed".into());
    }
    Ok(())
}

/// Opens the followed map at `size` and hands over once it shows its cards.
pub(super) fn opened(
    size: [u32; 2],
    run: impl FnOnce(&mut Reference<'_>, &Dashboard, loopback::Server, &Path) -> Result<()>,
) -> Result<()> {
    let [w, h] = size;
    let binary = PathBuf::from(std::env::var("DUI_BIN")?);
    let input = PathBuf::from(std::env::var("DUI_ROUTE_PROJECT")?);
    let root = PathBuf::from(std::env::var("DUI_ROUTE_PICTURES")?).join(format!("{w}x{h}"));
    fs::create_dir_all(&root)?;
    let home = tempfile::tempdir()?;
    let app = Dashboard::start(home.path(), &binary, &input)?;
    let (_process, origin) = app.open(&binary, home.path())?;
    let server = server_at(&origin).ok_or("missing viewer port")?;
    let mut url = origin.clone();
    url.query_pairs_mut().append_pair("reports", "all");
    let profile = tempfile::tempdir()?;
    let mut browser = Browser::viewer(&executable(), profile.path(), origin.port().ok_or("port")?)?;
    let mut page = Reference::attach(&mut browser, w, h)?;
    let focus = json!({"enabled":true});
    page.call("Emulation.setFocusEmulationEnabled", focus)?;
    page.call("Page.setWebLifecycleState", json!({"state":"active"}))?;
    page.call("Page.navigate", json!({"url":url.as_str()}))?;
    page.call("Page.bringToFront", json!({}))?;

    let opened = Instant::now();
    let mut switched = false;
    loop {
        if opened.elapsed() > Duration::from_secs(60) {
            return Err("the viewer did not open at the asked size".into());
        }
        thread::sleep(Duration::from_millis(50));
        let report = state(&mut page)?.unwrap_or_default();
        if report["ready"] != true || places(&report).len() != SCREENS {
            continue;
        }
        let is = |at: usize, side: u32| report["viewport"][at].as_f64() == Some(side.into());
        if is(0, w) && is(1, h) {
            break;
        }
        if !switched {
            page.click("#viewport", 0)?;
            switched = true;
        }
    }

    run(&mut page, &app, server, &root)
}

fn measure(size: [u32; 2]) -> Result<()> {
    opened(size, |page, app, server, root| {
        fill(page, app, server, root, size)
    })
}

fn fill(
    page: &mut Reference<'_>,
    app: &Dashboard,
    server: loopback::Server,
    root: &Path,
    size: [u32; 2],
) -> Result<()> {
    let filmed = std::env::var_os("DUI_SAVE_FILM").is_some();
    let source = app.project.join("src/features/dashboard/index.tsx");
    let original = fs::read_to_string(&source)?;
    if original.matches(TITLE).count() != 1 {
        return Err("expected one dashboard title".into());
    }
    let start = Instant::now();
    let mut saves: Vec<Save> = vec![];
    let mut have = BTreeSet::new();
    let mut filled = None;
    let mut half = false;
    let mut seen = None;
    let mut frames = vec![];
    let mut timeline = vec![];
    let mut pictures = vec![];
    loop {
        let is_over = filled.is_some() || start.elapsed() > MOST;
        let since_full = saves.iter().filter(|save| !save.filling).count();
        let is_due = saves.last().is_none_or(|save| save.at.elapsed() >= EVERY);
        if is_due {
            if is_over && (filled.is_none() || since_full >= AFTERWARDS) {
                break;
            }
            let title = TITLE.replace("Dashboard", &format!("{MARK}{}.", saves.len() + 1));
            let at = Instant::now();
            fs::write(&source, original.replace(TITLE, &title))?;
            saves.push(Save {
                at,
                filling: filled.is_none(),
                shown_ms: None,
            });
        }
        if filmed {
            shot(page, root, start, &mut frames)?;
        } else {
            thread::sleep(Duration::from_millis(10));
        }
        let report = state(page)?.unwrap_or_default();
        let now = Instant::now();
        if let Some(error) = report["error"].as_str().filter(|error| !error.is_empty()) {
            return Err(error.to_owned().into());
        }
        let rows = report["live"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        for row in rows.iter().filter(|row| row["painted"].is_u64()) {
            let screen = row["screen"].as_str().ok_or("screen id")?;
            if have.insert(screen.to_owned()) {
                let ms = start.elapsed().as_millis();
                println!("{:>2} of {SCREENS} after {ms} ms: {screen}", have.len());
                timeline.push(json!({"screen":screen,"ms":ms}));
            }
        }
        let still = |name: &str, frames: &[Value]| -> Result<()> {
            if let Some(name_of) = frames.last().and_then(|frame| frame["name"].as_str()) {
                fs::copy(root.join(name_of), root.join(name))?;
            }
            Ok(())
        };
        if !half && have.len() * 2 >= SCREENS {
            half = true;
            still("half.png", &frames)?;
        }
        if filled.is_none() && have.len() == SCREENS {
            filled = Some(start.elapsed().as_millis());
            still("full.png", &frames)?;
        }
        let shown = rows.iter().find(|row| row["screen"] == SHOWN);
        let number = shown.and_then(|row| row["painted"].as_u64());
        if number.is_some() && number != seen {
            seen = number;
            let path = format!("/api/live/model?number={}", number.unwrap_or_default());
            let model = loopback::get(server, &path, "fetch")?;
            let newest = save_in(&model.body);
            // The newest save by then can be the one that this picture does not show yet.
            let age = newest.and_then(|save| saves.get(save - 1));
            pictures.push(json!({
                "ms": start.elapsed().as_millis(), "save": newest, "of": saves.len(),
                "ageMs": age.map(|save| (now - save.at).as_millis()),
                "whileFilling": filled.is_none(),
                "condition": shown.map(|row| &row["condition"]),
                "times": shown.map(|row| &row["times"]),
            }));
            if let Some(newest) = newest {
                for save in saves.iter_mut().take(newest) {
                    save.shown_ms.get_or_insert((now - save.at).as_millis());
                }
            }
        }
    }
    let chrome = bounds(page, size)?;
    let report = state(page)?.unwrap_or_default();
    let result = json!({
        "size": size, "filmed": filmed, "screensWithPicture": have.len(),
        "allScreensMs": filled, "picturesOfTheShownScreen": pictures.len(), "firstOnTheMap": places(&report)[0]["route"],
        "whileFilling": summary(saves.iter().filter(|save| save.filling)),
        "whenFull": summary(saves.iter().filter(|save| !save.filling)),
    });
    println!("RESULT {result}");
    fs::write(
        root.join("result.json"),
        serde_json::to_vec_pretty(
            &json!({"result":result,"timeline":timeline,"pictures":pictures,"chrome":chrome}),
        )?,
    )?;
    if filmed {
        film(root, &frames)?;
        println!("FILM {}", root.join("saves.mp4").display());
    }
    Ok(())
}

#[test]
#[ignore = "requires the installed dashboard, the CLI, a GPUI Web build and a local Chromium"]
fn desktop() -> Result<()> {
    measure([1440, 920])
}

#[test]
#[ignore = "requires the installed dashboard, the CLI, a GPUI Web build and a local Chromium"]
fn mobile() -> Result<()> {
    measure([390, 844])
}

#[test]
fn a_picture_tells_its_save() {
    assert_eq!(save_in(br#"{"text":"Dashboard, save 12."}"#), Some(12));
    assert_eq!(save_in(b"Dashboard, save 3. Dashboard, save 12."), Some(12));
    assert_eq!(save_in(br#"{"text":"Dashboard"}"#), None);
}
