//! Save files that the page can take in alone, that it asks its server about, and about which it
//! says something that nobody answers. Counts the pictures of each save on the selected screen,
//! and how long the card calls its picture old after it shows the save (#1904, #1842).
use super::{
    saves::{EVERY, MARK, SCREENS, SHOWN, TITLE, film, opened, save_in},
    *,
};
use crate::loopback;

/// The first save of a kind also undoes the one before, and does not count.
const SAVES: usize = 7;
const PASSED: &str = "      {...props}\n    />";

#[derive(Clone, Copy)]
enum Kind {
    Alone,
    Unanswered,
    /// A part that others share and that exports more than components: Vite's page asks for a
    /// wider update.
    Answered,
}

struct Seen {
    at: Instant,
    kind: &'static str,
    counts: bool,
    shown_ms: Option<u128>,
    /// The number of complete pictures before the save, and by now.
    pictures: [u64; 2],
    old_again: Option<Instant>,
    old_again_ms: u128,
    held: Value,
}

fn summary(saves: &[Seen], kind: &str) -> Value {
    let of = || saves.iter().filter(|save| save.kind == kind && save.counts);
    let mut times: Vec<_> = of().filter_map(|save| save.shown_ms).collect();
    times.sort_unstable();
    let pictures: Vec<_> = of()
        .map(|save| save.pictures[1] - save.pictures[0])
        .collect();
    json!({
        "saves": of().count(), "shown": times.len(),
        "medianMs": times.get(times.len() / 2), "mostMs": times.last(), "ms": times,
        "picturesPerSave": pictures,
        "calledOldAgainMs": of().map(|save| save.old_again_ms).collect::<Vec<_>>(),
        "held": of().map(|save| save.held.clone()).collect::<Vec<_>>(),
    })
}

fn measure(size: [u32; 2]) -> Result<()> {
    opened(size, |page, app, server, root| {
        kinds(page, app, server, root, size)
    })
}

fn kinds(
    page: &mut Reference<'_>,
    app: &Dashboard,
    server: loopback::Server,
    root: &Path,
    size: [u32; 2],
) -> Result<()> {
    let filmed = std::env::var_os("DUI_SAVE_FILM").is_some();
    let title = app.project.join("src/features/dashboard/index.tsx");
    let button = app.project.join("src/components/ui/button.tsx");
    let titled = fs::read_to_string(&title)?;
    let shared = fs::read_to_string(&button)?;
    if titled.matches(TITLE).count() != 1 || shared.matches(PASSED).count() != 1 {
        return Err("expected the pinned dashboard sources".into());
    }

    let opening = Instant::now();
    loop {
        let report = state(page)?.unwrap_or_default();
        let rows = report["live"].as_array().map_or(&[][..], Vec::as_slice);
        let is_current = |row: &&Value| row["condition"] == "current" && row["painted"].is_u64();
        if rows.iter().filter(is_current).count() == SCREENS {
            break;
        }
        if opening.elapsed() > Duration::from_secs(180) {
            return Err("the map did not fill before the first save".into());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let report = state(page)?.unwrap_or_default();
    let card = places(&report).iter().find(|card| card["route"] == "/");
    let bounds_of = card.ok_or("no first screen")?["bounds"].clone();
    let at = |side: usize| bounds_of[side].as_f64().ok_or("rectangle value");
    page.press(at(0)? + at(2)? / 2., at(1)? + at(3)? / 2., 0)?;
    let pressed = Instant::now();
    while state(page)?.unwrap_or_default()["selection"]["route"] != "/" {
        if pressed.elapsed() > LIMIT {
            return Err("the first screen was not selected".into());
        }
        thread::sleep(Duration::from_millis(50));
    }

    let start = Instant::now();
    let mut saves: Vec<Seen> = vec![];
    let mut frames = vec![];
    let mut number = None;
    let mut newest = 0;
    let order = [Kind::Alone, Kind::Unanswered, Kind::Answered];
    loop {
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
        let rows = report["live"].as_array().map_or(&[][..], Vec::as_slice);
        let Some(row) = rows.iter().find(|row| row["screen"] == SHOWN) else {
            continue;
        };
        let painted = row["painted"].as_u64();
        if painted.is_some() && painted != number {
            number = painted;
            let path = format!("/api/live/model?number={}", painted.unwrap_or_default());
            newest = save_in(&loopback::get(server, &path, "fetch")?.body).unwrap_or_default();
        }
        let count = row["paintSequence"].as_u64().unwrap_or_default();
        let saved = saves.len();
        if let Some(save) = saves.last_mut() {
            save.pictures[1] = count;
            if newest == saved {
                if save.shown_ms.is_none() {
                    save.shown_ms = Some((now - save.at).as_millis());
                    save.held = json!([row["times"]["heldFor"], row["times"]["heldMs"]]);
                }
                let is_old = row["condition"] != "current" || row["number"] != row["painted"];
                if let Some(since) = save.old_again.take() {
                    save.old_again_ms += (now - since).as_millis();
                }
                save.old_again = is_old.then_some(now);
            }
        }
        if saves.last().is_some_and(|save| save.at.elapsed() < EVERY) {
            continue;
        }
        let Some(kind) = order.get(saved / SAVES) else {
            break;
        };
        let mark = format!("{MARK}{}.", saved + 1);
        let shown = titled.replace(TITLE, &TITLE.replace("Dashboard", &mark));
        let (file, text, kind) = match kind {
            Kind::Alone => (&title, shown, "alone"),
            Kind::Unanswered => {
                let says = "if (import.meta.hot) import.meta.hot.send('dui:unanswered', {})";
                (&title, format!("{shown}\n{says}\n"), "unanswered")
            }
            Kind::Answered => {
                let child = format!(
                    "      {{...props}}\n    >{{props.children === 'Download' ? '{mark}' : props.children}}</Comp>"
                );
                (&button, shared.replace(PASSED, &child), "answered")
            }
        };
        let at = Instant::now();
        fs::write(file, text)?;
        saves.push(Seen {
            at,
            kind,
            counts: !saved.is_multiple_of(SAVES),
            shown_ms: None,
            pictures: [count, count],
            old_again: None,
            old_again_ms: 0,
            held: Value::Null,
        });
    }
    let chrome = bounds(page, size)?;
    let result = json!({
        "size": size, "filmed": filmed,
        "alone": summary(&saves, "alone"),
        "unanswered": summary(&saves, "unanswered"),
        "answered": summary(&saves, "answered"),
    });
    println!("RESULT {result}");
    fs::write(
        root.join("asks.json"),
        serde_json::to_vec_pretty(&json!({"result":result,"chrome":chrome}))?,
    )?;
    if filmed {
        let last = frames.last().and_then(|frame| frame["name"].as_str());
        fs::copy(root.join(last.ok_or("no frames")?), root.join("last.png"))?;
        film(root, &frames)?;
        println!("FILM {}", root.join("saves.mp4").display());
    }
    if saves.iter().all(|save| save.shown_ms.is_none()) {
        return Err("no save ever showed".into());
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
