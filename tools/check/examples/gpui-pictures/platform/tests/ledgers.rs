//! What a comparison may prove: single values, whole replays and their mandatory views.
use super::{
    super::{
        compose::{Archive, Proof},
        content::{keyword, length},
        proofs::{
            Cells, Context, Picture, Shown, cell_form, host_findings, read_proofs, rewritten_model,
            same_length, same_value_tries, tried_pictures, value_words, write_host_proofs,
        },
        replicators::{changed, samples, validate},
    },
    *,
};
use std::{collections::HashSet, fs};

fn declare(property: &str, value: Json) -> Json {
    obj! { "property" => property, "value" => value }
}
fn names(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|cell| (*cell).to_owned()).collect()
}
fn uses(cells: &[&str]) -> HashSet<String> {
    names(cells).into_iter().collect()
}
#[test]
fn objects_are_equal_in_any_order_and_a_missing_entry_is_a_difference() -> Result<()> {
    assert_eq!(
        json("{'a':[1,{'b':null}],'c':2}")?,
        json("{'c':2,'a':[1,{'b':null}]}")?
    );
    for other in ["{'a':1}", "{'a':1,'c':null}", "{'a':1,'b':3}"] {
        assert_ne!(json("{'a':1,'b':2}")?, json(other)?);
    }
    Ok(())
}

const MIDDLE: &str = "style.truncationPosition=middle";

#[test]
fn a_model_without_a_cell_keeps_every_other_declaration() {
    let kind = |kind: &str| obj! { "kind" => kind };
    let forms = [
        length(4, "dp"),
        keyword("middle"),
        kind("color"),
        kind("lengthExpression"),
    ];
    assert_eq!(
        forms.each_ref().map(cell_form),
        [
            Some("length:dp".into()),
            Some("middle".into()),
            Some("color".into()),
            None
        ]
    );
    let cells = Cells::of(&obj! {});
    let one = obj! { "kind" => "number", "value" => 1 };
    let child = [
        declare("truncationPosition", keyword("middle")),
        declare("opacity", one),
    ];
    let mut model = obj! {
        "style" => [declare("width", length(4, "dp"))],
        "children" => [obj! { "style" => child }],
    };
    let kept = ["style.opacity=number", "style.width=length:dp"];
    assert_eq!(cells.uses(&model), uses(&[kept[0], MIDDLE, kept[1]]));
    cells.remove(&mut model, MIDDLE);
    assert_eq!(cells.uses(&model), uses(&kept));
}

#[test]
fn every_case_is_drawn_again_before_a_second_scene_and_the_declaring_one_first() {
    let picture = |name: &str, case: &str, own: &[&str]| Picture {
        name: name.into(),
        case: case.into(),
        is_equal: true,
        own: uses(own),
        uses: uses(&[MIDDLE]),
    };
    let pictures = [
        picture("a", "a", &[]),
        picture("c", "c", &[MIDDLE]),
        picture("b", "b", &[]),
        picture("a2", "a", &[]),
    ];
    let pictures: Vec<&Picture> = pictures.iter().collect();
    let tried = tried_pictures(&pictures, &names(&[MIDDLE, "style.unused=x"]));
    assert_eq!(tried.len(), 1);
    let order: Vec<&str> = tried[0].1.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(
        (tried[0].0.as_str(), order),
        (MIDDLE, vec!["c", "a", "b", "a2"])
    );
}

#[test]
fn a_host_proves_a_cell_only_where_the_value_changes_an_equal_picture() {
    let [a, b, c, d] = ["style.a=x", "style.b=x", "style.c=x", "style.d=x"];
    let picture = |name: &str, is_equal, cells: &[&str]| Picture {
        name: name.into(),
        is_equal,
        uses: uses(cells),
        ..Picture::default()
    };
    let pictures = [
        picture("one", true, &[a, b]),
        picture("near-one", false, &[c]),
    ];
    let light = || Some("one (light)".to_owned());
    let shown = [
        Shown {
            cell: a.into(),
            shown: light(),
            unseen: None,
        },
        Shown {
            cell: b.into(),
            shown: None,
            unseen: light(),
        },
    ];
    let found = host_findings(&names(&[a, b, c, d]), &pictures, &shown);
    let expected = [
        (a, "shown in one (light)"),
        (b, "no visible effect in one (light)"),
        (c, "used only where the pictures are not equal: near-one"),
    ];
    assert_eq!(
        found,
        expected.map(|(cell, finding)| (cell.to_owned(), finding.to_owned()))
    );
}

#[test]
fn a_length_is_written_in_another_unit_only_where_its_meaning_there_is_known() {
    let context = Context {
        font_size: Some(8.0),
        root_font_size: Some(16.0),
        screen: (200.0, 100.0),
    };
    let four = length(4, "px");
    for (amount, unit) in [
        (0.25, "rem"),
        (0.5, "em"),
        (3.0, "pt"),
        (2.0, "vw"),
        (4.0, "vh"),
        (2.0, "vmax"),
        (4.0, "dp"),
    ] {
        let found = same_length(&four, &format!("length:{unit}"), context);
        assert_eq!(found, Some(length(amount, unit)));
    }
    let bound = || obj! { "value" => 4, "unit" => "px" };
    let clamp =
        obj! { "kind" => "clamp", "min" => bound(), "preferred" => bound(), "max" => bound() };
    assert_eq!(same_length(&four, "clamp", context), Some(clamp));
    assert_eq!(same_length(&four, "length:ch", context), None);
    assert_eq!(
        same_length(&length(4, "percent"), "length:px", context),
        None
    );
}

#[test]
fn a_proven_value_is_written_in_another_form_with_the_same_meaning() -> Result<()> {
    let cells = Cells::of(&obj! {});
    let caret = |value: Json| Json::from([declare("caretWidth", value)]);
    let five = || length(5, "px");
    let host = |root: Json| {
        let size = obj! { "value" => 10, "unit" => "px" };
        obj! {
            "documentStyle" => obj! { "rootFontSize" => size },
            "components" => [obj! { "location" => obj! {}, "root" => root }],
        }
    };
    let rewritten = |root: Json, form: &str| {
        let proven = "style.caretWidth=length:px";
        rewritten_model(&cells, &host(root), proven, form, (200.0, 100.0))
    };
    let child = |style: Json| Json::from([obj! { "style" => style }]);
    // By the font size that its element has.
    let sized = obj! {
        "style" => [declare("fontSize", length(20, "px"))], "children" => child(caret(five())),
    };
    let (model, original) = rewritten(sized, "length:em").ok_or("no em")?;
    let root = &model["components"][0]["root"];
    assert_eq!(root["children"][0]["style"], caret(length(0.25, "em")));
    assert_eq!(
        (value_words(&original).as_str(), original),
        ("5 px", five())
    );
    // An inherited value moves to the parent, and a token resolves to it.
    let bare = || obj! { "children" => child(caret(five())) };
    let (model, _) = rewritten(bare(), "inherit").ok_or("not inherited")?;
    let root = &model["components"][0]["root"];
    assert_eq!(root["style"], caret(five()));
    assert_eq!(root["children"][0]["style"], caret(keyword("inherit")));
    let (model, _) = rewritten(bare(), "token").ok_or("no token")?;
    let root = &model["components"][0]["root"];
    assert!(root["children"][0]["style"][0]["value"]["kind"].is("token"));
    let values: Vec<&Json> = model["tokens"]
        .items()
        .iter()
        .map(|one| &one["value"])
        .collect();
    assert_eq!(values, [&five()]);
    assert!(rewritten(obj! { "style" => caret(five()) }, "inherit").is_none());
    Ok(())
}

#[test]
fn the_other_forms_of_a_proven_property_are_tried_and_nothing_else() {
    let of = |form: &str| format!("style.caretWidth={form}");
    let proven = [(of("length:px"), "field (light)".to_owned())];
    let mut wanted = [
        "length:px",
        "length:rem",
        "clamp",
        "token",
        "inherit",
        "auto",
    ]
    .map(of)
    .to_vec();
    wanted.push("style.caretWidthStep=length:px".into());
    let tries = same_value_tries(&proven, &wanted).into_iter();
    let cells: Vec<String> = tries.map(|one| one.cell).collect();
    assert_eq!(cells, ["length:rem", "clamp", "token", "inherit"].map(of));
}

#[test]
fn updating_one_host_preserves_required_comparisons_and_other_hosts() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let file = folder.path().join("platform-verdicts.json");
    let key = "android style.scrollEdgeLine=start end";
    let series = obj! { key => obj! { "narrow" => "equal", "wide" => "near" } };
    let before = obj! {
        "hosts" => obj! { "android" => obj! { "host" => "android" } },
        "cells" => obj! { key => "shown in narrow" }, "series" => &series,
    };
    fs::write(&file, before.text())?;
    let finding = [("style.a=x".to_owned(), "shown in example".to_owned())];
    write_host_proofs("gtk", obj! { "host" => "gtk" }, &finding, &file)?;
    let after = read_proofs(&file)?;
    assert_eq!(after["series"], series);
    assert!(after["cells"][key].is("shown in narrow"));
    assert!(after["cells"]["gtk style.a=x"].is("shown in example"));
    Ok(())
}

fn committed() -> Result<Json> {
    read_proofs(&repo().join("adapters/render-gpui/fixtures/platform-verdicts.json"))
}

/// The verdicts that a series must have: those of the saved comparison rows. Each view has the
/// scenes of `states`, some with the cell that they show.
fn required(host: &str, file: &str, frames: &[&str], states: &[(&str, &str)]) -> Result<Json> {
    let rows = fs::read_to_string(repo().join(".github/pr-evidence").join(file))?;
    let mut rows = rows.trim_end().lines();
    let header = "sample\tscale\tverdict\tRGB>2\tSDK change\tGPUI change\tcomparator\ttext\tvalues\tpainted\tomission change\tomission vs SDK";
    assert_eq!(rows.next(), Some(header));
    let mut samples: Vec<(String, &str, &str)> = Vec::new();
    for row in rows {
        let fields: Vec<&str> = row.split('\t').collect();
        assert_eq!(fields.len(), 12, "{row}");
        assert!(["equal", "near", "different"].contains(&fields[2]), "{row}");
        let key = format!("{}@{}x", fields[0], fields[1]);
        assert!(samples.iter().all(|(known, ..)| *known != key), "{key}");
        samples.push((key, fields[2], fields[10]));
    }
    let mut expected = obj! {};
    for width in [390, 1440] {
        for (scale, frame) in [1, 2]
            .into_iter()
            .flat_map(|scale| frames.iter().map(move |one| (scale, one)))
        {
            for (state, cell) in states {
                let key = format!("{width}{frame}-{state}@{scale}x");
                let at = samples.iter().position(|(known, ..)| *known == key);
                let (key, verdict, omission) = samples.remove(at.ok_or(key)?);
                if cell.is_empty() {
                    assert!(*state != "end" || omission == "0", "{key}");
                    continue;
                }
                assert!(omission.parse::<f64>()? > 0.0, "{key}");
                let name = format!("{host} {cell}");
                let known = expected[name.as_str()].clone();
                let known = if known.is_none() {
                    obj! {}
                } else {
                    known
                };
                expected.set(name, known.with(&key, verdict));
            }
        }
    }
    assert!(samples.is_empty(), "{samples:?}");
    Ok(expected)
}

#[test]
fn every_text_series_includes_all_measured_controls_and_their_actual_verdicts() -> Result<()> {
    let (apple, flutter) = ("appkit-values-truncation", "flutter-text-mask");
    let position = [
        ("middle", "style.truncationPosition=middle-balanced"),
        ("reset", "style.truncationPosition=end"),
        ("end", ""),
    ];
    let mask = [
        ("star", "style.textMask=text"),
        ("hash", "style.textMask=text"),
        ("plain", ""),
    ];
    let ledger = committed()?;
    for (host, expected) in [
        (
            apple,
            required(
                apple,
                "balanced-middle/after.tsv",
                &["", "-columns"],
                &position,
            )?,
        ),
        (
            flutter,
            required(flutter, "text-effects/flutter-text-mask.tsv", &[""], &mask)?,
        ),
    ] {
        let own = format!("{host} ");
        let known = ledger["series"]
            .entries()
            .iter()
            .filter(|(key, _)| key.starts_with(&own));
        assert_eq!(known.clone().count(), expected.entries().len());
        for (key, verdicts) in known {
            let wanted = &expected[key.as_str()];
            assert_eq!(verdicts.entries().len(), wanted.entries().len(), "{key}");
            for (view, verdict) in verdicts.entries() {
                assert_eq!(*verdict, wanted[view.as_str()], "{key} {view}");
            }
        }
    }
    Ok(())
}

/// A change of a document, by what it does.
type Change<'a> = (&'a str, &'a dyn Fn(&mut Json));

/// Changes one value of a document and expects that it is refused.
fn refused(document: &Json, check: impl Fn(&Json) -> Result<()>, changes: &[Change<'_>]) {
    for (name, change) in changes {
        let mut copy = document.clone();
        change(&mut copy);
        assert_ne!(copy, *document, "{name} changes nothing");
        assert!(check(&copy).is_err(), "{name}");
    }
}
/// The place of a value: `rows/0/cell`.
fn at<'a>(document: &'a mut Json, path: &str) -> &'a mut Json {
    path.split('/').fold(document, |value, part| {
        match (value, part.parse::<usize>()) {
            (Json::Arr(items), Ok(index)) => &mut items[index],
            (value, _) => value
                .get_mut(part)
                .unwrap_or_else(|| panic!("no {part} in {path}")),
        }
    })
}
fn list<'a>(document: &'a mut Json, path: &str) -> &'a mut Vec<Json> {
    if let Json::Arr(items) = at(document, path) {
        items
    } else {
        panic!("{path} is no list")
    }
}
fn add(document: &mut Json, path: &str, amount: f64) {
    let value = at(document, path);
    *value = Json::from(value.number() + amount);
}

#[test]
fn all_four_measured_views_are_mandatory_and_bound_to_the_right_controls() -> Result<()> {
    let data = samples(repo())?;
    validate(repo(), &data)?;
    let first = data["views"][0].clone();
    let swapped = |data: &mut Json| {
        let [a, b] = [0, 1].map(|at| data["views"][at]["rgba"].clone());
        *at(data, "views/0/rgba") = b;
        *at(data, "views/1/rgba") = a;
    };
    refused(
        &data,
        |data| validate(repo(), data),
        &[
            ("missing", &|data| drop(list(data, "views").pop())),
            ("duplicate", &|data| *at(data, "views/1") = first.clone()),
            ("wrong width", &|data| add(data, "views/0/width", 1.0)),
            ("one scale", &|data| {
                list(data, "views").retain(|view| view["scale"].num() == Some(1.0))
            }),
            ("swapped", &swapped),
            ("wrong control", &|data| {
                let mixed = data["views"][0]["rgba"]["mixed"].clone();
                *at(data, "views/0/rgba/nested") = mixed;
            }),
        ],
    );
    Ok(())
}

#[test]
fn the_change_covers_all_copies_and_nothing_outside_them() -> Result<()> {
    let input = &samples(repo())?["inputs"]["nested"];
    let before = vec![0; 390 * 844 * 4];
    let mut after = before.clone();
    for copy in 0..4 {
        for y in [44, 100] {
            for row in 0..48 {
                let start = ((y + 8 * copy + row) * 390 + 36 + 80 * copy) * 4;
                after[start..start + 64 * 4].fill(1);
            }
        }
    }
    let error = |after: &[u8]| {
        let found = changed(&before, after, input, (390, 1));
        found
            .err()
            .map(|error| error.to_string())
            .unwrap_or_default()
    };
    assert_eq!(error(&after), "");
    assert_eq!(error(&before), "unchanged tile");
    after[0] = 1;
    assert!(error(&after).contains("outside"));
    let one = ((44 + 24) * 390 + 276) * 4;
    after[one..one + 4].fill(0);
    assert_eq!(error(&after), "unchanged tile");
    Ok(())
}

/// The archived replay with the branches of the clamps as a new replay reports them. Publication
/// needs an actual draw of each branch, checked against both amounts of the toolkit.
fn replayed(archive: &Archive) -> Json {
    let scores = archive.replay["scores"].items().iter();
    let markers = scores.filter(|row| {
        let property = row["property"].str().unwrap_or_default();
        row["series"].is("device") && property.starts_with("listMarker")
    });
    let clamps = markers.map(|row| {
        let is_gap = row["property"].is("listMarkerGap");
        let trials = [5.0, 10.0].into_iter().flat_map(|px| {
            let marker = [23.0 - px, if is_gap { 5.0 } else { px }];
            [
                ("low", [px, px - 1.0, px + 1.0]),
                ("middle", [px - 1.0, px, px + 1.0]),
                ("high", [px - 1.0, px + 1.0, px]),
            ]
            .map(|(branch, operands)| {
                obj! { "branch" => branch, "operands" => operands, "px" => px, "marker" => marker }
            })
        });
        obj! {
            "width" => &row["width"], "height" => &row["height"], "scale" => &row["scale"],
            "property" => &row["property"], "wrongDoseMarks" => &row["changes"][0],
            "trials" => trials.collect::<Vec<_>>(),
        }
    });
    let clamps: Vec<Json> = clamps.collect();
    archive.replay.clone().with("clamps", clamps)
}

fn proven() -> Result<(Archive, Json, Proof)> {
    let archive = Archive::open(repo())?;
    let report = replayed(&archive);
    let proof = archive.verify(&report, &archive.verdicts)?;
    Ok((archive, report, proof))
}

#[test]
fn only_full_equivalences_with_independent_native_controls_can_register() -> Result<()> {
    let (archive, report, proof) = proven()?;
    assert_eq!((proof.findings.len(), proof.series.len()), (92, 92));
    let remaining = report["remaining"].items();
    for ((cell, finding), (key, views)) in proof.findings.iter().zip(&proof.series) {
        assert!(
            finding.starts_with("same picture as the proven "),
            "{finding}"
        );
        assert!(remaining.iter().all(|open| !open.is(cell)), "{cell}");
        assert_eq!(
            (key, views.entries().len()),
            (&format!("compose-styles {cell}"), 4)
        );
    }
    let near = archive.verdicts.replacen("equal", "near", 1);
    assert!(archive.verify(&report, &near).is_err());
    let verify = |report: &Json| archive.verify(report, &archive.verdicts).map(drop);
    refused(
        &report,
        verify,
        &[
            ("a row less", &|d| drop(list(d, "rows").remove(0))),
            ("a row twice", &|d| {
                let first = d["rows"][0].clone();
                list(d, "rows").push(first);
            }),
            ("a score less", &|d| drop(list(d, "scores").remove(0))),
            ("a failure less", &|d| drop(list(d, "failures").pop())),
            ("another omission", &|d| {
                *at(d, "scores/0/omission") = 8.into()
            }),
            ("no change", &|d| *at(d, "scores/0/changes/1") = 0.into()),
            ("no change of the host", &|d| {
                *at(d, "scores/0/hostChanges/0") = 0.into()
            }),
            ("another basis", &|d| add(d, "rows/0/basis", 1.0)),
            ("another value", &|d| add(d, "rows/0/values/1/value", 0.1)),
            ("another cell", &|d| {
                *at(d, "rows/0/cell") = "style.listMarkerSize=length:ch".into()
            }),
        ],
    );
    Ok(())
}

#[test]
fn both_marker_clamps_need_three_different_branches_at_each_amount() -> Result<()> {
    let (archive, report, _) = proven()?;
    let verify = |report: &Json| archive.verify(report, &archive.verdicts).map(drop);
    refused(
        &report,
        verify,
        &[
            ("no clamps", &|d| drop(d.take("clamps"))),
            ("a clamp less", &|d| drop(list(d, "clamps").pop())),
            ("a trial less", &|d| drop(list(d, "clamps/0/trials").pop())),
            ("no wrong amount", &|d| {
                *at(d, "clamps/0/wrongDoseMarks") = 0.into()
            }),
            ("equal operands", &|d| {
                *at(d, "clamps/0/trials/0/operands") = [5, 5, 5].into()
            }),
            ("another low", &|d| {
                *at(d, "clamps/0/trials/0/operands") = [6, 1, 7].into()
            }),
            ("no middle", &|d| {
                *at(d, "clamps/0/trials/1/operands") = [5, 5, 7].into()
            }),
            ("no high", &|d| {
                *at(d, "clamps/0/trials/5/operands") = [1, 10, 11].into()
            }),
            ("a wider marker", &|d| {
                add(d, "clamps/1/trials/3/marker/1", 1e-12)
            }),
            ("a moved marker", &|d| {
                add(d, "clamps/1/trials/3/marker/0", 1.0)
            }),
        ],
    );
    Ok(())
}

#[test]
fn a_ledger_needs_every_view_and_no_invented_observation() -> Result<()> {
    let (archive, _, proof) = proven()?;
    let variant = "compose-styles@metrics";
    let entry = committed()?["hosts"]["compose-styles"].clone();
    let (mut cells, mut series) = (obj! {}, obj! {});
    for ((cell, finding), (key, views)) in proof.findings.iter().zip(&proof.series) {
        cells.set(format!("{variant} {cell}"), finding.as_str());
        series.set(key.as_str(), views);
    }
    let ledger = obj! {
        "hosts" => obj! { variant => entry.with("options", ["--metric-lengths"]) },
        "cells" => cells, "series" => series,
    };
    let check = |ledger: &Json| archive.check_ledger(ledger, &proof);
    check(&ledger)?;
    check(&committed()?)?;
    let (id, key) = (&ledger["cells"].entries()[0].0, &proof.series[0].0);
    let cells = |ledger: &mut Json, change: &dyn Fn(&mut Json)| change(at(ledger, "cells"));
    let view = |ledger: &mut Json, change: &dyn Fn(&mut Json)| {
        let series = at(ledger, "series").get_mut(key);
        change(series.unwrap_or_else(|| panic!("no {key}")));
    };
    refused(
        &ledger,
        check,
        &[
            ("a view less", &|l| {
                view(l, &|views| drop(views.take("390x844@1x")))
            }),
            ("a near view", &|l| {
                view(l, &|views| views.set("1440x920@2x", "near"))
            }),
            ("a direct observation", &|l| {
                cells(l, &|cells| {
                    cells.set(id.as_str(), "shown in style.bullets_default (light)")
                });
            }),
            ("a cell less", &|l| cells(l, &|cells| drop(cells.take(id)))),
            ("an invented cell", &|l| {
                cells(l, &|cells| {
                    cells.set(format!("{variant} style.listMarkerGap=auto"), "shown in x")
                });
            }),
        ],
    );
    Ok(())
}
