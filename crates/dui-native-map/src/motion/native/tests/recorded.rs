//! Inputs and results recorded before each part of the converter became native.
use super::*;
use crate::motion::native::{geometry, layers, outlines, solved, timing, tracks, transitions};
use crate::motion::solvers::Solver;
use table::solver_values;

const NEAR: f64 = 1e-9;

#[test]
fn facts_of_every_kind_give_the_recorded_animations_and_reasons() {
    let mut kinds = std::collections::BTreeMap::new();
    let mut open = 0;
    let mut wrong = Vec::new();
    for line in include_str!("../../../../tests/motion_facts.jsonl").lines() {
        let row = json(line);
        let facts = row.at("facts").items();
        let options = row.at("options");
        let host = Styles {
            styles: row.at("styles").items().to_vec(),
            writes: row.at("writes").items().to_vec(),
            asked: RefCell::default(),
        };
        let mut cx = around(&host);
        cx.own_transform = truth(options.field("ownTransform"));
        cx.rtl = options.string("direction") == Some("rtl");
        if let Some(origin) = options.field("transformOrigin") {
            cx.origin = origin.clone();
        }
        let target = options.string("target").expect("target");
        let result = native_motion(&cx, target, facts);
        let kind = facts[0].string("motion").expect("kind of motion");
        *kinds.entry(kind.to_owned()).or_insert(0) += 1;
        open += usize::from(!result.at("unresolved").items().is_empty());
        if !agrees(row.at("result"), &result, NEAR) {
            wrong.push(format!("{line}\n  now {result:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}: {}", wrong.len(), wrong.join("\n"));
    assert_eq!(kinds.len(), 23, "{kinds:?}");
    assert_eq!(kinds.values().sum::<i32>(), 479);
    assert_eq!(open, 127);
}

fn compare(rows: &str, count: usize, read: impl Fn(&Cx, &str, &[F]) -> Read<F>) {
    let mut checked = 0;
    for line in rows.lines() {
        let row = json(line);
        let [name, args, expected] = row.items() else {
            panic!("a recorded row: {line}")
        };
        let name = name.text().expect("name");
        let result = with_cx(|c| read(c, name, args.items()));
        match expected.string("gap") {
            Some(gap) => assert_eq!(result, Err(gap.to_owned()), "{line}"),
            None => {
                let result = result.expect(line);
                assert!(
                    agrees(expected.at("ok"), &result, NEAR),
                    "{line}\n{result:?}"
                );
            }
        }
        checked += 1;
    }
    assert_eq!(checked, count);
}
fn pair([x, y]: [f64; 2]) -> F {
    F::List(vec![F::numeric(x), F::numeric(y)])
}
fn number(value: &F) -> f64 {
    value.number().unwrap_or(f64::NAN)
}

#[test]
fn preparation_keeps_transforms_repeats_and_colors() {
    let rows = include_str!("../../../../tests/motion_preparation.jsonl");
    compare(rows, 40, |c, name, args| {
        let arg = |i: usize| args.get(i).unwrap_or(&F::Null);
        let word = |i: usize| arg(i).text().unwrap_or_default();
        let run = |(timing, frames): (F, Vec<F>)| rec! {"timing" => timing, "frames" => frames};
        let around = |context: &F, read: &dyn Fn(&Cx) -> Read<F>| {
            let rtl = truth(context.field("rtl"));
            read(&Cx {
                rtl,
                segments: c.segments,
                origin: c.origin.clone(),
                ..*c
            })
        };
        match name {
            "partValue" => {
                let frames = [rec! {"offset" => 0., "value" => args.get(1 + 1)}];
                let track = tracks::part_track(word(0), arg(1), &frames, args.get(3))?;
                Ok(track.at("keyframes").items()[0].at("value").clone())
            }
            "partTrack" => tracks::part_track(word(0), arg(1), arg(2).items(), args.get(3)),
            "pointOf" => solved::point_of(args.first(), truth(args.get(1))).map(pair),
            "throughContainer" => around(arg(3), &|c| {
                let rule = rec! {"through" => arg(0)};
                geometry::through_container(c, &rule, arg(1), word(2) == "enter", arg(3))
            }),
            "toContainerEdge" => {
                around(arg(2), &|c| geometry::to_container_edge(c, arg(0), arg(1)))
            }
            "added" => layers::added(arg(0).items().to_vec(), args.get(1)).map(F::List),
            "piledUp" => {
                layers::piled_up(arg(0).at("timing"), arg(0).at("frames").items()).map(run)
            }
            "grouped" => {
                let frames = arg(0).at("frames").items();
                layers::grouped(arg(0).at("timing"), frames, arg(1)).map(run)
            }
            "scaleTracks" => {
                transitions::scale_tracks(word(0), arg(1).items(), args.get(2), None).map(F::List)
            }
            "rotateTracks" => {
                transitions::rotate_tracks(word(0), arg(1).items(), args.get(2), None).map(F::List)
            }
            "colorOf" => parts::color_of(args.first()),
            _ => panic!("no reader {name}"),
        }
    });
}

#[test]
fn solver_endpoints_retained_rows_and_unsupported_inputs() {
    let rows = include_str!("../../../../tests/motion_solvers.jsonl");
    compare(rows, 33, |c, name, args| {
        // The rows have the segments, or what the parser said in place of them.
        let c = &Cx {
            segments: |reason| Segments::Unknown(reason.to_owned()),
            origin: c.origin.clone(),
            ..*c
        };
        let arg = |i: usize| args.get(i).unwrap_or(&F::Null);
        let solver_input = |v: &F| {
            let (rule, values) = (v.at("rule"), v.at("values"));
            rec! {
                "platform" => v.at("platform"),
                "rule" => rule,
                "values" => solver_values(rule, values),
            }
        };
        match name {
            "framesAlong" => outlines::frames_along(c, arg(0)),
            "alongPath" => {
                let along = with(arg(0), rec! {"path" => arg(0).at("segments")});
                outlines::along_path(c, &along)
            }
            "decayOf" => c.math.solve(Solver::Decay, solver_input(arg(0))),
            "flingOf" => c.math.solve(Solver::Fling, solver_input(arg(0))),
            "smoothFrames" => outlines::smooth_frames(c, arg(0).items(), args.get(1)).map(F::List),
            "creeps" => solved::creeps(c, arg(0)).map(F::Bool),
            "restingAfter" => {
                solved::resting_after(c, arg(0), number(arg(1)), number(arg(2))).map(F::numeric)
            }
            "restSeconds" => {
                let input = with(arg(1), rec! {"spring" => arg(0), "threshold" => arg(2)});
                c.math.solve(Solver::Reach, input)
            }
            "springAt" => {
                let [place, speed, seconds] = [1, 2, 3].map(|i| number(arg(i)));
                let [place, speed] = solved::spring_at(c, arg(0), place, speed, seconds)?;
                Ok(rec! {"place" => place, "speed" => speed})
            }
            "springOf" => timing::spring_of(
                c,
                arg(0).text().unwrap_or_default(),
                arg(1),
                arg(2),
                number(arg(3)),
            ),
            "settlingSpring" => {
                let input = rec! {"seconds" => arg(0), "ratio" => arg(1)};
                c.math.solve(Solver::Settle, with(&input, arg(2).clone()))
            }
            "thinned" => {
                let rows: Vec<Vec<f64>> = arg(0).items().iter().map(numbers).collect();
                let kept = solved::thinned(c, &rows, number(arg(1)))?;
                Ok(F::List(
                    kept.iter().map(|&i| arg(0).items()[i].clone()).collect(),
                ))
            }
            _ => panic!("no reader {name}"),
        }
    });
}
