use super::*;

fn observation(state: &str) -> Observation {
    Observation {
        revision: "r1".into(),
        regions: vec![
            Selection {
                region: "page".into(),
                active_path: Some(vec!["cart".into(), state.into()]),
                origin: "route".into(),
            },
            Selection {
                region: "session".into(),
                active_path: Some(vec!["guest".into()]),
                origin: "session fixture".into(),
            },
        ],
        variables: BTreeMap::new(),
        available_actions: vec!["submit".into()],
        origin: "worker".into(),
    }
}

fn step(outcome: Result<&str, Gap>) -> Step {
    Step {
        action: "submit".into(),
        inputs: vec![],
        origin: "click".into(),
        outcome: outcome.map(String::from),
        guard: None,
        effects: None,
    }
}

fn trace(id: &str, result: &str) -> Replay {
    let mut second = step(Ok("end"));
    second.inputs = ["timer", "response"]
        .map(|sample| Input {
            sample: sample.into(),
            origin: "fixture".into(),
        })
        .into();
    Replay {
        id: id.into(),
        revision: "r1".into(),
        environment: "mobile".into(),
        observations: BTreeMap::from([
            ("start".into(), observation("ready")),
            ("end".into(), observation(result)),
        ]),
        initial: "start".into(),
        steps: vec![step(Ok("start")), second],
    }
}

#[test]
fn unchanged_click_preserves_both_histories_and_ordered_inputs() {
    let traces = [trace("a", "success"), trace("b", "retry")];
    let graph = project("r1", &[], &traces).expect("valid traces");
    assert_eq!(graph, project("r1", &[], &traces).expect("repeat"));
    assert_eq!(graph.configurations.len(), 6);
    assert_eq!(graph.edges.len(), 4);
    for ([first, second], replay) in graph.edges.as_chunks::<2>().0.iter().zip(&traces) {
        assert_eq!(first.from.replay, replay.id);
        assert_ne!(first.from, first.to);
        assert_eq!(
            graph.configurations[&first.from],
            graph.configurations[&first.to]
        );
        assert_eq!(first.to, second.from);
        let end = &graph.configurations[&second.to];
        assert_eq!(end.observation, &replay.observations["end"]);
        assert_eq!(end.environment, "mobile");
        assert_eq!(second.step.inputs, replay.steps[1].inputs);
        assert_eq!(second.step.guard, None);
        assert_eq!(second.step.effects, None);
    }
}

#[test]
fn candidates_and_gaps_do_not_create_edges() {
    let candidates = [Candidate {
        description: "empty".into(),
        origin: "cart".into(),
    }];
    let static_only = project("r1", &candidates, &[]).expect("source only");
    assert!(static_only.configurations.is_empty());
    assert_eq!(static_only.candidates, candidates);
    let mut traces = [trace("a", "retry")];
    traces[0].steps = [
        Gap::Disabled,
        Gap::Unvisited,
        Gap::MissingResponse("submit".into()),
        Gap::Failed("timeout".into()),
    ]
    .map(|gap| step(Err(gap)))
    .into();
    let graph = project("r1", &candidates, &traces).expect("explicit gaps");
    assert!(graph.edges.is_empty());
    assert_eq!(graph.configurations.len(), 1);
    assert_eq!(graph.gaps.len(), 4);
    for ((at, gap), step) in graph.gaps.iter().zip(&traces[0].steps) {
        assert_eq!(at.visit, 0);
        assert_eq!(*gap, step);
    }
}

#[test]
fn rejects_ambiguous_histories_stale_facts_and_missing_targets() {
    let mut traces = [trace("a", "success"), trace("a", "retry")];
    assert_eq!(
        project("r1", &[], &traces),
        Err(ProjectionError::DuplicateReplay("a"))
    );
    traces[1].id = "b".into();
    assert_eq!(
        project("r2", &[], &traces),
        Err(ProjectionError::MixedRevision("a"))
    );
    let mut stale = traces[1].observations.remove("end").expect("end");
    assert_eq!(
        project("r1", &[], &traces),
        Err(ProjectionError::MissingObservation {
            replay: "b",
            key: "end"
        })
    );
    stale.revision = "r0".into();
    traces[1].observations.insert("end".into(), stale);
    assert_eq!(
        project("r1", &[], &traces),
        Err(ProjectionError::MixedRevision("b"))
    );
}

#[test]
fn unknown_selections_are_valid_but_conflicting_or_empty_paths_are_not() {
    let mut replay = trace("a", "ready");
    let active = |r: &mut Replay, value| {
        r.observations.get_mut("start").expect("start").regions[0].active_path = value;
    };
    active(&mut replay, None);
    assert!(project("r1", &[], std::slice::from_ref(&replay)).is_ok());
    for path in [vec![], vec!["ready".into(), " ".into()]] {
        active(&mut replay, Some(path));
        assert!(matches!(
            project("r1", &[], std::slice::from_ref(&replay)),
            Err(ProjectionError::InvalidSelection {
                key: "start",
                region: "page",
                ..
            })
        ));
    }
    active(&mut replay, Some(vec!["idle".into()]));
    let session = &mut replay.observations.get_mut("start").expect("start").regions[1];
    session.region = "page".into();
    assert!(matches!(
        project("r1", &[], &[replay]),
        Err(ProjectionError::InvalidSelection {
            key: "start",
            region: "page",
            ..
        })
    ));
}
