//! The height of a line of text in a look of an Apple toolkit. A label is higher than the ascent and
//! descent of its font, and its text stands at the top of it. A look that names a font size without
//! a height would center the bare line instead, half a point too low.
use super::*;

/// How high a label with one line is, by font size.
pub(crate) struct Heights(Vec<(f64, f64)>);

/// Every label among the parts of a case: what has a font and a frame.
fn labels<'a>(value: &'a F, found: &mut Vec<(f64, f64)>) {
    let size = value
        .at("font")
        .at("pointSize")
        .number()
        .filter(|size| *size != 0.);
    if let (Some(size), true) = (size, value.at("frame").is_object()) {
        found.push((
            size,
            value.at("frame").at("height").number().unwrap_or(f64::NAN),
        ));
        return;
    }
    let inner: Box<dyn Iterator<Item = &'a F>> = match value {
        F::List(items) => Box::new(items.iter()),
        F::Record(fields) => Box::new(fields.iter().map(|(_, field)| field)),
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => return,
    };
    for one in inner {
        labels(one, found);
    }
}

/// Whether an object of JavaScript lists this number before the names, in its own order.
fn is_index(n: f64) -> bool {
    n >= 0. && n.fract() == 0. && n < 4_294_967_295.
}

impl Heights {
    /// The height that most labels of the cases have. Of two that are as frequent the first counts, in
    /// the order of an object of JavaScript: whole numbers by size, the others as they were met.
    pub fn of(cases: &F) -> Self {
        let mut found = Vec::new();
        for (_, case) in cases.pairs() {
            labels(case.at("parts"), &mut found);
        }
        let mut counts: Vec<(f64, Vec<(f64, usize)>)> = Vec::new();
        for (size, height) in found {
            // Less than the font needs is a label that something scales.
            if height < size {
                continue;
            }
            let at = counts
                .iter()
                .position(|(own, _)| *own == size)
                .unwrap_or_else(|| {
                    counts.push((size, Vec::new()));
                    counts.len() - 1
                });
            let heights = &mut counts[at].1;
            match heights.iter_mut().find(|(own, _)| *own == height) {
                Some((_, count)) => *count += 1,
                None => heights.push((height, 1)),
            }
        }
        let most = |(size, mut heights): (f64, Vec<(f64, usize)>)| {
            heights.sort_by(|(a, _), (b, _)| match (is_index(*a), is_index(*b)) {
                (true, true) => a.total_cmp(b),
                (a, b) => b.cmp(&a),
            });
            heights.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            heights.first().map(|(height, _)| (size, *height))
        };
        Self(counts.into_iter().filter_map(most).collect())
    }

    /// The height of a line as a share of the font size, so that a text of the app in another size
    /// has its own. A size that no label has keeps the bare line of the font.
    pub fn line(&self, size: f64) -> F {
        match self.0.iter().find(|(own, _)| *own == size) {
            Some((_, height)) => {
                obj! { lineHeight: obj! { kind: "number", value: rounded_to(height / size, 1e6) } }
            }
            None => obj! { lineHeight: "normal" },
        }
    }
}

/// The part with what `of` gives for every font size that it names. What a style says itself stays.
pub(crate) fn typeset(part: &F, of: &impl Fn(f64) -> F) -> F {
    let add = |style: &F| match style.at("fontSize").number() {
        Some(size) => obj! { _: of(size), _: style },
        None => style.clone(),
    };
    let mut out = part.clone();
    if part.at("style").is_object() {
        out.put("style", add(part.at("style")));
    }
    if part.has("when") {
        let styled = |one: &F| {
            if one.at("style").is_object() {
                obj! { _: one, style: add(one.at("style")) }
            } else {
                one.clone()
            }
        };
        out.put(
            "when",
            F::List(part.at("when").items().iter().map(styled).collect()),
        );
    }
    if part.has("parts") {
        out.put(
            "parts",
            F::List(
                part.at("parts")
                    .items()
                    .iter()
                    .map(|child| typeset(child, of))
                    .collect(),
            ),
        );
    }
    out
}

#[test]
fn the_most_frequent_height_wins_and_a_tie_keeps_whole_numbers_first() {
    let label = |size: f64, height: f64| obj! { font: obj! { pointSize: size }, frame: obj! { height: height } };
    let cases = obj! {
        a: obj! { parts: obj! { labels: [label(13., 16.5), label(13., 16.), label(11., 9.)] } },
        b: obj! { parts: obj! { title: label(17., 21.), more: obj! { deep: [label(17., 20.5), label(17., 20.5)] } } },
    };
    let heights = Heights::of(&cases);
    let share = |size| heights.line(size).at("lineHeight").at("value").number();
    assert_eq!(share(13.), Some(1.230769));
    assert_eq!(share(17.), Some(1.205882));
    assert_eq!(heights.line(11.), obj! { lineHeight: "normal" });
    let part = obj! { style: obj! { fontSize: 11, lineHeight: 4 }, parts: [obj! { when: [rule(["a"], obj! { fontSize: 13 })] }] };
    let set = typeset(&part, &|size| heights.line(size));
    assert_eq!(set.at("style").at("lineHeight").number(), Some(4.));
    assert!(
        set.at("parts").items()[0].at("when").items()[0]
            .at("style")
            .at("lineHeight")
            .is_object()
    );
}
