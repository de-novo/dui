//! The lines of the list of expectations that a running server decides.

use crate::{
    fresh::like_fresh,
    live::Live,
    plan::{Change, Plan},
    saved::Saved,
};
use std::{
    collections::BTreeMap,
    error::Error,
    thread,
    time::{Duration, Instant},
};

pub type Found = Result<String, Box<dyn Error>>;
type Check = fn(&Plan, &mut Live) -> Found;

pub const ALL: [(u32, &str, Check); 7] = [
    (3, "a save of the shown screen shows within seconds", quick),
    (3, "a save shows in every screen that uses it", everywhere),
    (
        7,
        "an error keeps the last picture and says where it is",
        broken,
    ),
    (9, "a repair brings the picture back by itself", repaired),
    (
        10,
        "a change that needs a reload shows, never as an old picture",
        reloaded,
    ),
    (17, "of many saves only the last one stays", many),
    // The criterion of issue 1745, not one of the list.
    (0, "the pictures are those of a fresh start", like_fresh),
];

/// Saves in a row that the time of one save is measured with.
const SAVES: usize = 20;
/// The maintainer's targets: the middle and the slow end of [`SAVES`].
const MIDDLE: Duration = Duration::from_secs(2);
const SLOW: Duration = Duration::from_secs(3);
/// How long an error stands before it is repaired, and how often the picture is looked at.
const STANDS: Duration = Duration::from_secs(10);
const LOOK: Duration = Duration::from_millis(250);
/// How long nothing may come any more after the last picture.
const REST: Duration = Duration::from_secs(5);

/// Waits until nothing came for a while: a file that was just put back shows as well.
pub fn settled(live: &mut Live) -> Result<(), Box<dyn Error>> {
    live.hear()?;
    loop {
        let before = live.pictures.len();
        if let Err(error) = live.until("the end of loading", |live| Ok(live.quiet())) {
            // Many screens may take longer than any one step, as long as they come.
            if live.pictures.len() == before {
                return Err(error);
            }
            continue;
        }
        let heard = live.pictures.len();
        live.for_a_while(REST)?;
        if live.quiet() && live.pictures.len() == heard {
            return Ok(());
        }
    }
}

/// Waits for the first picture of every screen. Says which are missing when that takes long.
pub fn all_drawn(live: &mut Live) -> Result<(), Box<dyn Error>> {
    const LONG: Duration = Duration::from_secs(60);
    let since = Instant::now();
    live.hear()?;
    while !live.quiet() && since.elapsed() < LONG {
        live.for_a_while(LOOK)?;
    }
    if !live.quiet() {
        println!("{}", first_pictures(live, since.elapsed()));
    }
    settled(live)?;
    let last = live
        .screens
        .values()
        .filter_map(|screen| screen.heard)
        .max();
    let time = last.and_then(|last| last.checked_duration_since(since));
    println!("{}", first_pictures(live, time.unwrap_or_default()));
    Ok(())
}

/// How many screens have a picture, and what the others say.
fn first_pictures(live: &Live, time: Duration) -> String {
    let current = |screen: &str| condition(live, screen) == "current";
    let (drawn, others): (Vec<_>, Vec<_>) =
        (live.screens.iter()).partition(|(name, _)| current(name));
    let mut said = format!(
        "{} of {} screens have a picture after {time:.1?}",
        drawn.len(),
        live.screens.len()
    );
    for (name, screen) in others {
        let reason = screen.reason.as_deref().unwrap_or("no reason");
        said += &format!("\n  {name} is {}: {reason}", screen.condition);
    }
    said
}

fn number(live: &Live, screen: &str) -> Option<u64> {
    live.screens.get(screen).and_then(|screen| screen.number)
}

fn condition<'l>(live: &'l Live, screen: &str) -> &'l str {
    live.screens
        .get(screen)
        .map_or("unknown", |screen| &screen.condition)
}

fn numbers(live: &Live) -> BTreeMap<String, Option<u64>> {
    let screens = live.screens.iter();
    screens
        .map(|(name, screen)| (name.clone(), screen.number))
        .collect()
}

/// Waits for a current picture of `screen` that holds `text`, and says when it came.
fn shows(live: &mut Live, screen: &str, text: &str) -> Result<Instant, Box<dyn Error>> {
    let mut read = None;
    live.until(&format!("{text:?} in {screen}"), |live| {
        let picture = number(live, screen);
        if condition(live, screen) != "current" || picture == read {
            return Ok(false);
        }
        read = picture;
        live.holds(screen, text)
    })?;
    let heard = live.screens.get(screen).and_then(|screen| screen.heard);
    Ok(heard.ok_or("no picture")?)
}

fn quick(plan: &Plan, live: &mut Live) -> Found {
    let mut found = Vec::new();
    let mut slow_ones = false;
    for (name, change) in [("text", &plan.text), ("color", &plan.color)] {
        settled(live)?;
        let file = Saved::open(&plan.app, change)?;
        let mut times = Vec::new();
        let mut steps: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for save in 0..SAVES {
            let started = Instant::now();
            file.save(&change.value(save))?;
            let heard = shows(live, &plan.shown, &change.shown(save))?;
            let time = heard.checked_duration_since(started);
            times.push(time.ok_or("a picture from before the save has the value already")?);
            for (step, time) in &live.screens[&plan.shown].steps {
                steps.entry(step.clone()).or_default().push(*time);
            }
        }
        times.sort();
        let (middle, slow) = (times[SAVES / 2], times[SAVES * 19 / 20]);
        let slowest = times[SAVES - 1];
        slow_ones |= middle > MIDDLE || slow > SLOW;
        let steps: Vec<_> = steps
            .into_iter()
            .map(|(step, mut times)| {
                times.sort_by(f64::total_cmp);
                format!("{step} {:.0}", times[times.len() / 2])
            })
            .collect();
        let steps = steps.join(", ");
        found.push(format!(
            "{name}: {SAVES} saves, median {middle:.2?}, p95 {slow:.2?}, slowest {slowest:.2?} ({steps})"
        ));
    }
    if slow_ones {
        return Err(format!("too slow: {}", found.join("; ")).into());
    }
    Ok(found.join("; "))
}

fn everywhere(plan: &Plan, live: &mut Live) -> Found {
    settled(live)?;
    let before = numbers(live);
    let change = &plan.shared;
    let file = Saved::open(&plan.app, change)?;
    let started = Instant::now();
    file.save(&change.value(0))?;
    for screen in &change.screens {
        shows(live, screen, &change.shown(0))?;
    }
    let time = started.elapsed();
    live.until("the end of loading", |live| Ok(live.quiet()))?;
    for (screen, picture) in &before {
        if !change.screens.contains(screen) && number(live, screen) != *picture {
            return Err(format!("{screen} was drawn again and does not use the change").into());
        }
    }
    Ok(format!("{} screens in {time:.2?}", change.screens.len()))
}

fn broken(plan: &Plan, live: &mut Live) -> Found {
    let (file, line) = break_shown(plan, live)?;
    drop(file);
    settled(live)?;
    Ok(line)
}

fn pictures_stay(live: &Live, before: &BTreeMap<String, Option<u64>>) -> Result<(), String> {
    let gone = before
        .iter()
        .find(|(screen, picture)| picture.is_some() && number(live, screen) != **picture);
    match gone {
        Some((screen, _)) => Err(format!("{screen} lost its last good picture to the error")),
        None => Ok(()),
    }
}

/// Saves an error and checks what the shown screen says of it.
fn break_shown<'p>(plan: &'p Plan, live: &mut Live) -> Result<(Saved<'p>, String), Box<dyn Error>> {
    settled(live)?;
    number(live, &plan.shown).ok_or("the shown screen has no picture")?;
    let before = numbers(live);
    let picture = live.model(&plan.shown)?;
    let file = Saved::open(&plan.app, &plan.text)?;
    let line = file.break_syntax()?;
    let time = live.until("the error", |live| {
        pictures_stay(live, &before)?;
        Ok(condition(live, &plan.shown) == "failed")
    })?;
    // The error stands for a while, and all the time the last good picture is there.
    let failed = Instant::now();
    while failed.elapsed() < STANDS {
        live.for_a_while(LOOK)?;
        pictures_stay(live, &before)?;
        if condition(live, &plan.shown) != "failed" {
            return Err("the error is no longer said while it stands".into());
        }
        if live.model(&plan.shown)? != picture {
            return Err("the last good picture is not served while the error stands".into());
        }
    }
    let screen = &live.screens[&plan.shown];
    let reason = screen.reason.as_deref().unwrap_or_default();
    let name = plan.text.file.to_string_lossy();
    if !reason.contains(&*name) || !names_line(reason, line) {
        return Err(format!("the reason does not name {name}:{line}: {reason}").into());
    }
    Ok((file, format!("{name}:{line} after {time:.2?}")))
}

/// Whether `line` stands in `reason` as a number of its own, not as a part of a longer one such
/// as the time in an address.
fn names_line(reason: &str, line: usize) -> bool {
    let mut numbers = reason.split(|letter: char| !letter.is_ascii_digit());
    numbers.any(|number| number.parse() == Ok(line))
}

fn repaired(plan: &Plan, live: &mut Live) -> Found {
    let (file, _) = break_shown(plan, live)?;
    let started = Instant::now();
    file.save(&plan.text.value(0))?;
    shows(live, &plan.shown, &plan.text.shown(0))?;
    let time = started.elapsed();
    drop(file);
    settled(live)?;
    let failed: Vec<_> = live
        .screens
        .iter()
        .filter(|(_, screen)| screen.condition == "failed")
        .collect();
    if !failed.is_empty() {
        return Err(format!("still failed: {failed:?}").into());
    }
    Ok(format!("after {time:.2?}"))
}

fn reloaded(plan: &Plan, live: &mut Live) -> Found {
    /// How long a page may not know yet that its server wants it to load again.
    const UNKNOWING: Duration = Duration::from_secs(1);
    settled(live)?;
    let before = number(live, &plan.shown);
    let change: &Change = &plan.reload;
    let file = Saved::open(&plan.app, change)?;
    let started = Instant::now();
    file.save(&change.value(0))?;
    let mut looked_new = Duration::ZERO;
    live.until("the new picture", |live| {
        let old = number(live, &plan.shown) == before;
        if old && condition(live, &plan.shown) == "current" {
            looked_new = started.elapsed();
        }
        Ok(!old && condition(live, &plan.shown) == "current")
    })?;
    if !live.holds(&plan.shown, &change.shown(0))? {
        return Err("the new picture does not have the change".into());
    }
    let time = started.elapsed();
    if looked_new > UNKNOWING {
        return Err(format!("the old picture passed for a new one for {looked_new:.2?}").into());
    }
    Ok(format!(
        "after {time:.2?}; the old picture was unmarked for {looked_new:.2?}"
    ))
}

fn many(plan: &Plan, live: &mut Live) -> Found {
    const PACE: Duration = Duration::from_millis(100);
    settled(live)?;
    let heard = live.pictures.len();
    let change = &plan.text;
    let file = Saved::open(&plan.app, change)?;
    for save in 0..SAVES {
        file.save(&change.value(save))?;
        thread::sleep(PACE);
    }
    let last = change.shown(SAVES - 1);
    let saved = Instant::now();
    let time = shows(live, &plan.shown, &last)? - saved;
    live.until("the end of loading", |live| Ok(live.quiet()))?;
    let drawn = live.pictures.len() - heard;
    live.for_a_while(REST)?;
    if live.pictures.len() - heard != drawn {
        return Err("pictures still came after the last one".into());
    }
    if !live.holds(&plan.shown, &last)? {
        return Err("the last picture is not of the last save".into());
    }
    Ok(format!(
        "{SAVES} saves, {drawn} pictures, the last {time:.2?} after the last save"
    ))
}

#[cfg(test)]
mod tests {
    use super::names_line;

    #[test]
    fn a_line_is_not_a_part_of_a_longer_number() {
        assert!(names_line("src/index.tsx:73:17 Unexpected token", 73));
        assert!(names_line("Unexpected token (73:17)", 73));
        assert!(!names_line("refuses /src/index.tsx?t=1798157333124", 73));
    }
}
