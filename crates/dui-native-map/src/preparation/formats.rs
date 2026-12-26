//! A format sheet reports only controls whose state is determined by a
//! single run. A range intersecting several runs cannot select one style.
use super::*;

pub(super) fn rows(v: &F) -> Option<F> {
    let config = v.field("configuration")?;
    if !node(config) {
        return None;
    }
    let args = config.at("arguments");
    if !args.has("groups") {
        return Some(F::object([]));
    }
    let F::List(groups) = args.at("groups") else {
        return None;
    };
    let styles = list(args.at("formattingStyles"));
    if !groups.iter().chain(styles).all(node) {
        return None;
    }
    let selected = styles
        .iter()
        .map(|style| {
            F::Bool(v.has("chosen") && style.at("arguments").field("styleKey") == v.field("chosen"))
        })
        .collect();
    let rows = groups
        .iter()
        .map(|group| {
            let components = list(group.at("arguments").at("components"));
            F::List(
                components
                    .iter()
                    .map(|c| {
                        F::Bool(
                            c.at("arguments").string("componentKey").map(last)
                                == Some("formattingStyles"),
                        )
                    })
                    .collect(),
            )
        })
        .collect();
    Some(F::object([
        ("selected", F::List(selected)),
        ("rows", F::List(rows)),
    ]))
}

fn attributes<'a>(source: &'a F, range: &F) -> Option<&'a F> {
    let F::List(runs) = source.at("runs") else {
        return source.field("attributes");
    };
    let (start, end) = if range == &F::Null {
        (0., f64::INFINITY)
    } else {
        let start = range.items().first()?.number()?;
        (start, start + range.items().get(1)?.number()?)
    };
    let mut found = None;
    for run in runs {
        let interval = run.at("range").items();
        let from = interval.first()?.number()?;
        if from < end && start < from + interval.get(1)?.number()? {
            if found.is_some() {
                return None;
            }
            found = Some(run.field("attributes")?);
        }
    }
    found
}

fn only(v: &F, keys: &[&str]) -> bool {
    v.pairs()
        .iter()
        .all(|(name, _)| keys.contains(&name.as_str()))
}
fn line(v: &F) -> bool {
    !list(v).is_empty() && v.number() != Some(0.) && v.text().map(last) != Some("none")
}

fn from_attributes(given: &F) -> Option<F> {
    let attrs = if node(given) {
        given.at("arguments")
    } else {
        given
    };
    if !only(
        attrs,
        &[
            "font",
            "foregroundColor",
            "underlineStyle",
            "strikethroughStyle",
            "paragraphStyle",
        ],
    ) {
        return None;
    }
    let style = attrs.at("paragraphStyle");
    if style != &F::Null && !node(style) {
        return None;
    }
    let paragraph = style.at("arguments");
    if !only(paragraph, &["alignment", "textLists"]) {
        return None;
    }
    let lists = list(paragraph.at("textLists"))
        .iter()
        .map(|one| one.at("arguments").at("markerFormat").clone())
        .collect();
    Some(F::object([
        ("fonts", attrs.at("font").clone()),
        ("textColors", attrs.at("foregroundColor").clone()),
        (
            "underlinePresent",
            F::Bool(line(attrs.at("underlineStyle"))),
        ),
        (
            "strikethroughPresent",
            F::Bool(line(attrs.at("strikethroughStyle"))),
        ),
        ("textAlignments", paragraph.at("alignment").clone()),
        ("textLists", F::List(lists)),
    ]))
}

fn descriptor(v: &F) -> Option<F> {
    if !node(v) {
        return None;
    }
    let args = v.at("arguments");
    let provided = args
        .field("attributes")
        .filter(|a| **a != F::Null)
        .or_else(|| attributes(args.at("string").at("arguments"), args.at("range")));
    let mut format = if let Some(attrs) = provided {
        from_attributes(attrs)?
    } else if args.has("string") {
        return None;
    } else {
        F::object([])
    };
    for (k, value) in args.pairs() {
        if !matches!(k.as_str(), "attributes" | "string" | "range") {
            format.put(k, value.clone());
        }
    }
    Some(format)
}

fn place(out: &mut F, key: &str, given: &F, labels: &[&str]) -> Option<()> {
    let names = list(given);
    if names.is_empty() {
        return Some(());
    }
    let [one] = names else {
        return None;
    };
    let name = one
        .at("arguments")
        .string("nsTextAlignment")
        .or_else(|| one.text())?;
    out.put(
        key,
        index(labels.iter().position(|&label| label == last(name))?)?,
    );
    Some(())
}

pub(super) fn facts(v: &F, word: bool) -> Option<F> {
    let value = v.field("value")?;
    if !word && value == &F::Null {
        return Some(F::object([]));
    }
    let format = if word {
        from_attributes(value)?
    } else {
        descriptor(value)?
    };
    if !only(
        &format,
        &[
            "fonts",
            "textColors",
            "underlinePresent",
            "strikethroughPresent",
            "textAlignments",
            "textLists",
            "formattingStyleKey",
        ],
    ) {
        return None;
    }
    let fonts = list(format.at("fonts"));
    let colors = list(format.at("textColors"));
    let mut numbers = F::object([]);
    let weights = v.at("weights");
    let underline = flag(&format, "underlinePresent");
    let strike = flag(&format, "strikethroughPresent");
    if let Some(font) = fonts.first() {
        let weight = weights.at(font.at("weight").string("value")?).number()?;
        if font.at("size").string("unit") != Some("dp") {
            return None;
        }
        let italic = flag(font.at("italic"), "value");
        if word {
            if italic || underline || strike || !colors.is_empty() {
                return None;
            }
            numbers.put("font-size", font.at("size").at("value").clone());
            numbers.put("font-weight", num(weight));
            return Some(F::object([("numbers", numbers)]));
        }
        numbers = holding(&[
            ("bold", weight >= weights.at("semibold").number()?),
            ("italic", italic),
        ]);
    }
    if word || colors.len() > 1 || fonts.len() > 1 {
        return None;
    }
    merge(
        &mut numbers,
        &holding(&[("underline", underline), ("strikethrough", strike)]),
    );
    place(
        &mut numbers,
        "alignment",
        format.at("textAlignments"),
        &["left", "center", "right", "justified"],
    )?;
    place(
        &mut numbers,
        "list",
        format.at("textLists"),
        &["disc", "hyphen", "decimal"],
    )?;
    let mut out = F::object([("numbers", numbers)]);
    if let Some(color) = colors.first() {
        out.put("color", F::Text(color.text()?.to_lowercase()));
    }
    Some(out)
}
