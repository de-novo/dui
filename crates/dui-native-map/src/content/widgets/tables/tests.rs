//! Direct helper calls captured from the previous reader's seven test
//! files. Keep the measured AppKit examples, including half-point rounding.
use super::{F, args, dressing, merge, parts, sections, spacing, text, widths, without};

fn resized(values: &F, given: &F, rule: &F) -> F {
    let mut columns = values
        .items()
        .iter()
        .enumerate()
        .map(|(index, c)| {
            let width = c.at("width").number().expect("column width");
            widths::Column {
                index,
                view: c.at("column"),
                width,
                initial: width,
            }
        })
        .collect::<Vec<_>>();
    if widths::resize(&mut columns, given, rule).is_err() {
        return F::Null;
    }
    F::List(columns.iter().map(|c| F::numeric(c.width)).collect())
}

fn dress(given: &F) -> F {
    let mut row = F::object([("control", F::object([("kind", text("list-row"))]))]);
    dressing::apply(&mut row, given);
    let mut unread = F::object([]);
    for k in row.at("unread").items().iter().filter_map(F::text) {
        unread.assign(k, given.field(k))
    }
    F::object([
        ("slots", row.at("slots").clone()),
        ("numbers", merge(row.at("control").at("numbers"), &F::Null)),
        ("unread", unread),
        ("tints", merge(row.at("tints"), &F::Null)),
    ])
}

fn titled(view: &F, rule: &F) -> F {
    let out = parts::titled(&F::object([("content", view.at("rows").clone())]), rule);
    let mut result = without(&out, &["content"]);
    result.put("rows", out.at("content").clone());
    result
}

#[test]
fn recorded_table_helpers() {
    for (i, line) in include_str!("../../../../tests/table_helpers.jsonl")
        .lines()
        .enumerate()
    {
        let (name, input, want): (String, Vec<F>, F) =
            serde_json::from_str(line).expect("recorded table call");
        let arg = |i: usize| input.get(i).unwrap_or(&F::Null);
        let got = match name.as_str() {
            "resizedWidths" => resized(arg(0), arg(1), arg(2)),
            "cellLines" => sections::lines(arg(0)).unwrap_or(F::Null),
            "sectionNumbers" => {
                let kinds = arg(0).items().iter().map(F::text).collect::<Vec<_>>();
                F::List(
                    (0..kinds.len())
                        .map(|i| {
                            sections::position(
                                &kinds,
                                i,
                                arg(1).text() == Some("plain"),
                                arg(2) != &F::Bool(false),
                            )
                        })
                        .collect(),
                )
            }
            "asTable" => sections::collection(arg(0), arg(1)),
            "spaced" => F::List(spacing::spaced(arg(0).items(), arg(1))),
            "dressOf" => dress(arg(0)),
            "inColumns" => titled(arg(0), arg(1)),
            other => panic!("unknown table helper {other}"),
        };
        assert_eq!(got.to_json(), want.to_json(), "case {} {name}", i + 1);
    }
}

#[test]
fn lookup_stops_at_null_but_ignores_an_omitted_argument() {
    let names = F::List(vec![text("title"), text("label")]);
    let row = F::object([(
        "arguments",
        F::object([("title", F::Null), ("label", text("B"))]),
    )]);
    assert_eq!(super::first(args(&row), &names), Some(&F::Null));
    assert_eq!(
        super::first(&without(args(&row), &["title"]), &names),
        Some(&text("B"))
    );
    assert_eq!(
        super::first(
            &F::object([
                ("title", F::object([("\0undefined", F::Bool(true))])),
                ("label", text("B"))
            ]),
            &names
        ),
        Some(&text("B"))
    );
}
