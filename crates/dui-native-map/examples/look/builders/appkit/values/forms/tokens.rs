//! Token ink is located relative to the centered plain text at the same size.
use super::*;

const WORDS: &str = "variant:plain|plain-squared";
const PLAIN: &str = "token-field.plain-regular";

fn line_top(f: &impl Measurements, id: &str, size: &str) -> Read<f64> {
    let plain = format!("token-field.plain-{size}");
    let case = f.case(
        &plain,
        &["cell/font", "geometry/frame", "scenes/light/measured/words"],
    )?;
    let font = case.at("cell").at("font");
    let middle = (value(frame(&case), "height")?
        - nearest(value(font, "ascender")?)
        - nearest(-value(font, "descender")?))
        / 2.;
    Ok(round(
        metric(&sample(f, id, "words")?, "y")? - metric(probe(&case, &plain, "words")?, "y")?
            + middle,
    ))
}

struct Spacing {
    start: f64,
    side: f64,
    gap: f64,
}
fn spacing(f: &impl Measurements, variant: &str) -> Read<Spacing> {
    let bare = variant.starts_with("plain");
    let id = if bare {
        "token-field.plain-squared-regular"
    } else if variant.is_empty() {
        "token-field-regular"
    } else {
        "token-field.squared-regular"
    };
    let words = sample(f, id, "words")?;
    let x = metric(&words, "x")?;
    let (start, next) = if bare {
        let case = f.case(PLAIN, &["scenes/light/text"])?;
        (
            metric(case.at("scenes").at("light").at("text"), "x")?,
            metric(&sample(f, id, "second")?, "x")? - x,
        )
    } else {
        let along = sample(f, id, "along")?;
        let start_at = |index: usize| {
            along
                .items()
                .get(index)
                .and_then(|point| point.items().first())
                .and_then(F::number)
                .ok_or_else(|| format!("missing token {index} in {id}"))
        };
        let start = start_at(0)?;
        (start, start_at(1)? - start)
    };
    if variant == "plain" {
        return Ok(Spacing {
            start,
            side: 0.,
            gap: 0.,
        });
    }
    let side = nearest(x - metric(&words, "bearing")? - start);
    // NSString measures the sample word “Ada” at 23.31 points.
    Ok(Spacing {
        start,
        side,
        gap: nearest(next - 23.31 - 2. * side),
    })
}

fn during(variant: &str, group: Sized, baseline: &mut F, when: &mut Vec<F>) {
    if variant.is_empty() {
        *baseline = overlay(baseline.clone(), &group.regular);
        when.extend(group.entries);
    } else {
        let test = format!("variant:{variant}");
        when.push(condition(&[&test], group.regular));
        for mut entry in group.entries {
            let mut tests = vec![text(&test)];
            tests.extend_from_slice(entry.at("if").items());
            entry.put("if", F::List(tests));
            when.push(entry);
        }
    }
}

pub(super) fn apply(f: &impl Measurements, root: &mut F) -> Read<()> {
    let mut field = overlay(
        root.at("style").clone(),
        &F::object([("alignItems", text("start")), ("overflow", text("hidden"))]),
    );
    let mut fields = root.at("when").items().to_vec();
    let regular = "token-field-regular";
    let corner = sample(f, regular, "corner")?
        .number()
        .ok_or("missing token corner")?;
    let mut token = F::object([
        ("alignItems", text("start")),
        ("shrink", number(0.)),
        ("borderRadius", number(nearest(round(corner)))),
        ("background", F::Text(f.color("token", regular, "token")?)),
    ]);
    let mut tokens = Vec::new();
    let mut ink = F::object([("whiteSpace", text("nowrap"))]);
    let mut lines = Vec::new();
    let mut commas = Vec::new();
    for variant in ["", "squared", "plain", "plain-squared"] {
        let Spacing { start, side, gap } = spacing(f, variant)?;
        let bare = variant.starts_with("plain");
        let mut sizes = std::collections::BTreeMap::new();
        for size in SIZES {
            let id = if variant.is_empty() {
                format!("token-field-{size}")
            } else {
                format!("token-field.{variant}-{size}")
            };
            let height = value(frame(&f.case(&id, &["geometry/frame"])?), "height")?;
            let (top, h) = if bare {
                (0., height)
            } else {
                let down = sample(f, &id, "down")?;
                let run = down
                    .items()
                    .first()
                    .ok_or_else(|| format!("missing token height in {id}"))?;
                let top = value(run, "start")?;
                (top, value(run, "end")? - top)
            };
            sizes.insert(size, (height, top, h, round(line_top(f, &id, size)? - top)));
        }
        let outer = sized(|s| {
            Ok(F::object([
                ("height", number(sizes[s].0)),
                ("paddingStart", number(start)),
                ("gap", number(gap)),
            ]))
        })?;
        let inner = sized(|s| {
            Ok(F::object([
                ("marginTop", number(sizes[s].1)),
                ("height", number(sizes[s].2)),
                ("paddingX", number(side)),
            ]))
        })?;
        let line = sized(|s| Ok(F::object([("marginTop", number(sizes[s].3))])))?;
        during(variant, outer, &mut field, &mut fields);
        during(variant, inner, &mut token, &mut tokens);
        let first = lines.len();
        during(variant, line, &mut ink, &mut lines);
        if bare {
            commas.extend_from_slice(&lines[first..]);
        }
    }
    tokens.push(condition(
        &[WORDS],
        F::object([
            ("background", text("#00000000")),
            ("borderRadius", number(0.)),
        ]),
    ));
    commas.push(condition(
        &["variant:plain-squared"],
        F::object([("width", number(0.))]),
    ));
    let content = F::object([
        ("name", text("words")),
        ("style", ink),
        ("when", F::List(lines)),
        ("slot", text("item")),
    ]);
    let comma = F::object([
        ("name", text("comma")),
        ("only", words(&[WORDS, "!last"])),
        (
            "style",
            F::object([("marginTop", number(line_top(f, PLAIN, "regular")?))]),
        ),
        ("when", F::List(commas)),
        ("text", text(",")),
    ]);
    let part = F::object([
        ("name", text("token")),
        ("source", text("measured")),
        ("repeat", text("slot:content")),
        ("style", token),
        ("when", F::List(tokens)),
        ("parts", list([content, comma])),
    ]);
    root.put("style", field);
    root.put("when", F::List(fields));
    root.put("parts", list([part]));
    Ok(())
}
