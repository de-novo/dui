//! How GTK's own animations move, from what scripts/platforms/gtk-host/motion.py saw: after each
//! frame of an animation of one second, where the pixels of the two pages lay. Each value that
//! changed is compared with the standard easing curves, and the nearest is recorded with how far
//! it was off, in points or in steps of 255. The start of the animation is free: GTK takes the
//! time of a frame for it, not that of the call.
use crate::{
    fit::{Series, fit},
    nearest, round,
};
use dui_native_map::foundation::{fact::FactValue as F, number::js_text};

type Read<T> = Result<T, String>;
/// A page fainter than this does not show its colors well enough to be read.
const CLEAR: f64 = 200.;
/// Bytes and points: a change of less is rounding.
const STILL: f64 = 2.;
/// The blue of a pixel names its page.
const FIRST: f64 = 0.;
const SECOND: f64 = 255.;

fn number(value: &F, what: &str) -> Read<f64> {
    value
        .number()
        .ok_or_else(|| format!("{what} is not a number"))
}
fn numbers<const N: usize>(value: &F, what: &str) -> Read<[f64; N]> {
    let found = list(value, what)?.iter().map(|one| number(one, what));
    let found: Vec<_> = found.collect::<Read<_>>()?;
    found
        .try_into()
        .map_err(|_| format!("{what} does not have {N} numbers"))
}
fn list<'a>(value: &'a F, what: &str) -> Read<&'a [F]> {
    match value {
        F::List(items) => Ok(items),
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) | F::Record(_) => {
            Err(format!("{what} is not a list"))
        }
    }
}
fn record<'a>(value: &'a F, what: &str) -> Read<&'a [(String, F)]> {
    match value {
        F::Record(fields) => Ok(fields),
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) | F::List(_) => {
            Err(format!("{what} is not a record"))
        }
    }
}
fn samples<'a>(case: &'a F, name: &str) -> Read<&'a [F]> {
    match list(
        case.at("samples"),
        &format!("the list of samples of {name}"),
    )? {
        [] => Err(format!("{name} has no samples")),
        samples => Ok(samples),
    }
}

/// Pixels in a line that show consecutive ones of a page.
struct Piece {
    at: f64,
    count: f64,
    from: f64,
    page: f64,
    opacity: f64,
}
fn pieces(line: &F) -> Read<Vec<Piece>> {
    let piece = |one| {
        let [at, count, from, page, opacity] = numbers(one, "a piece of a line")?;
        Ok(Piece {
            at,
            count,
            from,
            page,
            opacity,
        })
    };
    list(line, "a line of pixels")?.iter().map(piece).collect()
}

/// What one sample shows, by name.
struct Seen {
    at: f64,
    parts: Vec<(&'static str, f64)>,
}
impl Seen {
    fn part(&self, name: &str) -> Option<f64> {
        let found = self.parts.iter().find(|(part, _)| *part == name);
        found.map(|(_, value)| *value)
    }
}
/// A page that is out of sight has no place, and neither has one too faint to read its colors.
fn seen(sample: &F, room: [f64; 2]) -> Read<Seen> {
    let at = number(sample.at("at"), "the time of a sample")?;
    let [width, height] = numbers(sample.at("size"), "the size of a sample")?;
    let mut parts = vec![("width", width), ("height", height)];
    let row = pieces(sample.at("row"))?;
    let column = pieces(sample.at("column"))?;
    let half = room[1] / 2.;
    let crosses = |one: &&Piece| one.at <= half && one.at + one.count > half;
    let middle = column.iter().find(crosses);
    if let Some(middle) = middle.or(column.first()).or(row.first()) {
        parts.push(("opacity", middle.opacity));
        if middle.opacity >= CLEAR {
            parts.push(("page", middle.page));
            for (name, line, page) in [
                ("first x", &row, FIRST),
                ("first y", &column, FIRST),
                ("second x", &row, SECOND),
                ("second y", &column, SECOND),
            ] {
                let piece = line.iter().find(|one| one.page == page);
                parts.extend(piece.map(|piece| (name, piece.at - piece.from)));
            }
        }
    }
    Ok(Seen { at, parts })
}

/// The values that change during an animation, each with its easing.
fn moves(all: &[Seen], names: &[&str], duration: f64) -> Read<F> {
    let mut moves = F::object([]);
    for name in names {
        let samples = all.iter().filter_map(|one| Some((one.at, one.part(name)?)));
        let samples: Series = samples.collect();
        let (Some(&(_, from)), Some(&(_, to))) = (samples.first(), samples.last()) else {
            continue;
        };
        if (to - from).abs() <= STILL {
            continue;
        }
        let found = fit(&[samples], [duration]);
        if found.choice.is_none() {
            return Err(format!("no curve is like the {name}"));
        }
        let ends = [("from", F::numeric(from)), ("to", F::numeric(to))];
        let mut one = F::object(ends);
        one.put("easing", F::Text(found.easing));
        one.put("off", F::numeric(found.off));
        moves.put(name, one);
    }
    Ok(moves)
}
/// The edge of the revealer at which its child stays while the size changes.
fn held(all: &[Seen], place: &str, size: &str, whole: f64) -> Option<&'static str> {
    let far = |one: &Seen, edge: &str| {
        let moved = match edge {
            "end" => one.part(size)? - whole,
            _ => 0.,
        };
        Some((one.part(place)? - moved).abs())
    };
    let stays = |edge: &&str| {
        all.iter()
            .all(|one| far(one, edge).is_none_or(|far| far <= STILL))
    };
    ["start", "end"].into_iter().find(stays)
}
/// The cases of a widget. GTK turns some in depth, and the renderer of the host draws no such turn.
fn cases(
    host: &F,
    widget: &str,
    room: [f64; 2],
    read: impl Fn(&str, &[Seen]) -> Read<F>,
) -> Read<F> {
    let mut facts = Vec::new();
    for (name, case) in record(host.at(widget), widget)? {
        if name.starts_with("swing") || name.starts_with("rotate") {
            continue;
        }
        let all = samples(case, name)?.iter().map(|one| seen(one, room));
        let read = all
            .collect::<Read<Vec<_>>>()
            .and_then(|all| read(name, &all));
        facts.push((
            name.clone(),
            read.map_err(|error| format!("{name}: {error}"))?,
        ));
    }
    Ok(F::Record(facts))
}
fn revealer(all: &[Seen], room: [f64; 2], duration: f64) -> Read<F> {
    let mut found = moves(all, &["width", "height", "opacity"], duration)?;
    for (place, size, whole) in [
        ("first x", "width", room[0]),
        ("first y", "height", room[1]),
    ] {
        if let (Some(one), Some(edge)) = (found.field(size), held(all, place, size, whole)) {
            let mut one = one.clone();
            one.put("held", F::Text(edge.to_owned()));
            found.put(size, one);
        }
    }
    Ok(found)
}
fn stack(name: &str, all: &[Seen], duration: f64) -> Read<F> {
    if name.ends_with("-size") {
        // The places of the pages follow the size.
        return moves(all, &["width", "height"], duration);
    }
    let parts = [
        "width", "height", "first x", "first y", "second x", "second y",
    ];
    let found = moves(all, &parts, duration)?;
    // What the middle shows is a blend of the two pages only while neither moves.
    if found.pairs().is_empty() {
        return moves(all, &["page"], duration);
    }
    Ok(found)
}

/// The middle of the white knob of a switch in each sample.
fn knobs(name: &str, case: &F) -> Read<Series> {
    let mut found = Vec::new();
    for sample in samples(case, name)? {
        let mut before = 0.;
        for run in list(sample.at("row"), "the row of a switch")? {
            let [color, count] = run.items() else {
                return Err(format!("{name} has a run without a color and a length"));
            };
            let count = number(count, "the length of a run")?;
            if color.text() == Some("ffffffff") {
                let at = number(sample.at("at"), "the time of a sample")?;
                found.push((at, before + count / 2.));
                break;
            }
            before += count;
        }
    }
    if found.is_empty() {
        return Err(format!("{name} shows no knob"));
    }
    Ok(found)
}
fn switch(cases: &F) -> Read<F> {
    let series = record(cases, "switch")?
        .iter()
        .map(|(name, case)| knobs(name, case));
    let series: Vec<_> = series.collect::<Read<_>>()?;
    if series.is_empty() {
        return Err("no switch was seen".to_owned());
    }
    let durations: Vec<_> = (1..=16).map(|step| f64::from(step) * 25.).collect();
    let found = fit(&series, durations.iter().copied());
    let duration = found.choice.ok_or("no curve is like the switch")?;
    Ok(F::object([
        ("easing", F::Text(found.easing)),
        ("duration", F::numeric(durations[duration])),
        ("off", F::numeric(found.off)),
    ]))
}

/// How long the arc of the spinner takes for a turn: the slope of its first end over time.
fn spinner(case: &F) -> Read<F> {
    struct End {
        at: f64,
        first: usize,
        length: f64,
    }
    let mut rings = Vec::new();
    for sample in samples(case, "the spinner")? {
        let ring = list(sample.at("turn"), "the ring of a spinner")?.iter();
        let ring = ring.map(|ink| number(ink, "the ink of a ring"));
        let at = number(sample.at("at"), "the time of a sample")?;
        rings.push((at, ring.collect::<Read<Vec<_>>>()?));
    }
    // The first frame can come before the ring is drawn.
    let steps = rings.iter().map(|(_, ring)| ring.len()).max().unwrap_or(0);
    let mut ends = Vec::new();
    for (at, ring) in rings {
        if !ring.is_empty() && ring.len() != steps {
            return Err("the rings of the spinner differ in length".to_owned());
        }
        let strongest = ring.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let strong = |place: usize| ring[place] > strongest * 0.6;
        let begins = |place: &usize| strong(*place) && !strong((place + steps - 1) % steps);
        if strongest > 128.
            && let Some(first) = (0..ring.len()).find(begins)
        {
            let length = (0..steps).filter(|place| strong(*place)).count() as f64;
            ends.push(End { at, first, length });
        }
    }
    let begun = ends
        .first()
        .ok_or("the arc of the spinner was not seen")?
        .at;
    let steps = steps as f64;
    let mut turns = 0.;
    let mut before = 0;
    let line: Vec<_> = ends
        .iter()
        .map(|end| {
            if end.first < before {
                turns += 1.;
            }
            before = end.first;
            (end.at - begun, turns + end.first as f64 / steps)
        })
        .collect();
    let mean = |values: &mut dyn Iterator<Item = f64>| values.sum::<f64>() / line.len() as f64;
    let middle = mean(&mut line.iter().map(|(at, _)| *at));
    let height = mean(&mut line.iter().map(|(_, turn)| *turn));
    let along = mean(
        &mut line
            .iter()
            .map(|(at, turn)| (at - middle) * (turn - height)),
    );
    let slope = along / mean(&mut line.iter().map(|(at, _)| (at - middle) * (at - middle)));
    let turn_ms = nearest(1. / slope);
    if !turn_ms.is_finite() {
        return Err("the arc of the spinner does not turn".to_owned());
    }
    let far = line
        .iter()
        .map(|(at, turn)| (height + slope * (at - middle) - turn).abs());
    let length = mean(&mut ends.iter().map(|end| end.length));
    Ok(F::object([
        ("turnMs", F::numeric(turn_ms)),
        ("arc", F::numeric(round(length / steps))),
        ("off", F::numeric(round(far.fold(0., f64::max)))),
    ]))
}

pub(crate) fn facts(seen: &F) -> Read<F> {
    let (size, duration) = (seen.at("size"), seen.at("duration"));
    let room = numbers(size, "the size")?;
    let lasts = number(duration, "the duration")?;
    let revealers = cases(seen, "revealer", room, |_, all| revealer(all, room, lasts))?;
    let stacks = cases(seen, "stack", room, |name, all| stack(name, all, lasts))?;
    Ok(F::object([
        ("schemaVersion", F::numeric(1.)),
        ("defaults", seen.at("defaults").clone()),
        ("size", size.clone()),
        ("duration", duration.clone()),
        ("revealer", revealers),
        ("stack", stacks),
        ("switch", switch(seen.at("switch"))?),
        ("spinner", spinner(seen.at("spinner").at("spinning"))?),
    ]))
}

/// The recorded form: JSON with one space, and each move on a line of its own.
pub(crate) fn json(facts: &F) -> Read<String> {
    fn write(out: &mut String, value: &F, depth: usize) -> Read<()> {
        let moves = value.field("from").is_some();
        let gap = |depth| match moves {
            true => " ".to_owned(),
            false => format!("\n{}", " ".repeat(depth)),
        };
        let mut group = |ends: [&str; 2], items: &mut dyn Iterator<Item = (Option<&str>, &F)>| {
            out.push_str(ends[0]);
            let mut first = true;
            for (key, item) in items {
                out.push_str(if first { "" } else { "," });
                out.push_str(&gap(depth + 1));
                if let Some(key) = key {
                    out.push_str(&serde_json::to_string(key).map_err(|error| error.to_string())?);
                    out.push_str(": ");
                }
                write(out, item, depth + 1)?;
                first = false;
            }
            if !first {
                out.push_str(&gap(depth));
            }
            out.push_str(ends[1]);
            Ok(())
        };
        match value {
            F::List(items) => group(["[", "]"], &mut items.iter().map(|item| (None, item))),
            F::Record(fields) => {
                let mut fields = fields.iter().map(|(key, item)| (Some(key.as_str()), item));
                group(["{", "}"], &mut fields)
            }
            F::Number(number) => {
                out.push_str(&js_text(number.value));
                Ok(())
            }
            F::Null | F::Bool(_) | F::Text(_) => {
                out.push_str(&serde_json::to_string(value).map_err(|error| error.to_string())?);
                Ok(())
            }
        }
    }
    let mut out = String::new();
    write(&mut out, facts, 0)?;
    out.push('\n');
    Ok(out)
}
