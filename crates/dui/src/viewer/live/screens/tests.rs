use super::*;

fn inputs(answers: &[(&str, Option<&str>)]) -> ServedInputs {
    let list: Vec<Value> = answers
        .iter()
        .map(|(url, sha256)| json!({"url": url, "destination": "script", "sha256": sha256}))
        .collect();
    crate::served_inputs::ServedFacts::of(&json!({"served": {"inputs": list}})).inputs
}

fn answers(answers: &[(&str, Option<&str>)]) -> ServedAnswers {
    ServedAnswers::of(inputs(answers))
}

/// The name of the screen to draw next, and whether it loads.
fn next(screens: &Screens, shown: &str, taken: &[&str]) -> Option<(String, bool)> {
    let taken = taken.iter();
    let taken = taken
        .map(|name| ((*name).to_owned(), Cancel::new()))
        .collect();
    let (name, job) = screens.next(shown, &ServedInputs::new(), &taken)?;
    Some((name, matches!(job, Job::Load)))
}

fn outcome(picture: Result<(), &str>, answers: &[(&str, Option<&str>)]) -> Outcome {
    Outcome {
        picture: picture
            .map(|()| (Arc::from(&b"{}"[..]), Value::Null))
            .map_err(str::to_owned),
        inputs: inputs(answers),
        refused: Vec::new(),
        failed: Vec::new(),
        kept: None,
    }
}

fn screens() -> Screens {
    let mut screens = Screens::new(["a", "b", "c"].map(str::to_owned).to_vec(), 1);
    screens.finish(
        "a",
        outcome(Ok(()), &[("/a", Some("1")), ("/shared", Some("1"))]),
        2,
    );
    screens.finish(
        "b",
        outcome(Ok(()), &[("/b", Some("1")), ("/shared", Some("1"))]),
        3,
    );
    screens.finish("c", outcome(Ok(()), &[("/c", Some("1"))]), 4);
    screens
}

fn condition(screens: &Screens, name: &str) -> Condition {
    screens.known[name].condition.clone()
}

#[test]
fn a_change_loads_the_screens_it_reaches_and_no_other() {
    let mut screens = screens();
    screens.compare(
        "a",
        &answers(&[("/shared", Some("2")), ("/c", Some("1"))]),
        5,
    );
    assert_eq!(
        condition(&screens, "a"),
        Condition::Current,
        "it stays live"
    );
    assert_eq!(condition(&screens, "b"), Condition::Loading);
    assert_eq!(condition(&screens, "c"), Condition::Current);
    assert_eq!(screens.report(Some(4)).len(), 1);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
    assert_eq!(next(&screens, "a", &["b"]), None);
}

#[test]
fn a_refused_file_marks_the_picture_old_and_its_repair_needs_no_loading() {
    let mut screens = screens();
    screens.compare("c", &answers(&[("/b", None)]), 5);
    let Condition::Failed(reason) = condition(&screens, "b") else {
        panic!("the picture is old");
    };
    assert!(reason.ends_with("/b"));
    assert!(screens.model(3).is_some(), "the last good picture stays");
    screens.compare("c", &answers(&[("/b", Some("1"))]), 6);
    assert_eq!(condition(&screens, "b"), Condition::Current);
}

#[test]
fn a_page_that_opens_without_a_script_of_the_picture_takes_no_place() {
    let mut screens = screens();
    let opened = || {
        let mut opened = outcome(Ok(()), &[("/b?t=5", None), ("/shared", Some("1"))]);
        opened.picture = Ok((Arc::from(&b"[]"[..]), Value::Null));
        opened.refused = opened
            .inputs
            .keys()
            .filter(|input| input.url == "/b?t=5")
            .cloned()
            .collect();
        opened
    };
    assert!(screens.finish("b", opened(), 5).is_some());
    let refused = Condition::Failed("The server refuses /b".to_owned());
    assert_eq!(condition(&screens, "b"), refused);
    assert!(screens.model(3).is_some(), "the last good picture stays");
    // What the server said itself is the better reason.
    let said = Condition::Failed("b.tsx:3:1 missing bracket".to_owned());
    screens.set_condition("b", said.clone(), 6);
    assert!(screens.finish("b", opened(), 7).is_some());
    assert_eq!(condition(&screens, "b"), said);
    // A screen that never had the script shows what its page makes of it.
    assert!(screens.finish("a", opened(), 8).is_none());
    assert_eq!(condition(&screens, "a"), Condition::Current);
}

#[test]
fn a_page_that_opens_afresh_does_not_repeat_what_was_wrong_before() {
    let mut screens = screens();
    let threw = outcome(Err("Error: no notes (b.ts:5)"), &[("/b", Some("2"))]);
    screens.finish("b", threw, 5);
    screens.forget_failure("b", 6);
    assert_eq!(condition(&screens, "b"), Condition::Loading);
    // The next version of the script does not compile.
    let mut opened = outcome(Ok(()), &[("/b?t=5", None)]);
    opened.refused = opened.inputs.keys().cloned().collect();
    screens.finish("b", opened, 7);
    let Condition::Failed(reason) = condition(&screens, "b") else {
        panic!("the page did not open");
    };
    assert!(!reason.contains("no notes"), "{reason}");
    assert!(screens.model(3).is_some(), "the last good picture stays");
    // A picture that is right stays so.
    screens.forget_failure("a", 8);
    assert_eq!(condition(&screens, "a"), Condition::Current);
}

#[test]
fn a_server_that_is_gone_makes_every_picture_old_until_it_is_back() {
    let mut screens = screens();
    screens.server_gone(5);
    for name in ["a", "b", "c"] {
        assert!(
            matches!(condition(&screens, name), Condition::Failed(_)),
            "{name}"
        );
    }
    screens.compare("a", &answers(&[("/b", Some("1"))]), 6);
    assert_eq!(condition(&screens, "b"), Condition::Current);
}

#[test]
fn the_same_picture_again_is_no_new_one() {
    let mut screens = screens();
    screens.finish("a", outcome(Ok(()), &[("/a", Some("2"))]), 5);
    assert!(screens.model(2).is_some(), "the viewer has it already");
    assert!(screens.model(5).is_none());
    assert_eq!(condition(&screens, "a"), Condition::Current);
    assert_eq!(screens.loaded("a"), inputs(&[("/a", Some("2"))]));
    let mut other = outcome(Ok(()), &[]);
    other.picture = Ok((Arc::from(&b"[]"[..]), Value::Null));
    screens.finish("a", other, 6);
    assert!(screens.model(6).is_some());
}

#[test]
fn a_failed_screen_waits_for_another_answer() {
    let mut screens = screens();
    screens.finish("b", outcome(Err("throws"), &[("/b", Some("2"))]), 5);
    let failed = Condition::Failed("throws".to_owned());
    screens.compare("a", &answers(&[("/b", Some("2"))]), 6);
    assert_eq!(condition(&screens, "b"), failed);
    assert!(screens.model(3).is_some());
    screens.compare("a", &answers(&[("/b", Some("3"))]), 7);
    assert_eq!(condition(&screens, "b"), Condition::Loading);
    screens.finish("b", outcome(Err("throws"), &[("/b", Some("3"))]), 8);
    screens.compare("a", &answers(&[("/b", Some("1"))]), 9);
    assert_eq!(
        condition(&screens, "b"),
        Condition::Current,
        "the change was taken back"
    );
}

#[test]
fn the_nearest_waiting_screen_comes_first() {
    let names = ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec();
    let mut screens = Screens::new(names, 1);
    let mut order = Vec::new();
    while let Some((name, _)) = next(&screens, "d", &[]) {
        screens.finish(&name, outcome(Ok(()), &[]), 2);
        order.push(name);
    }
    assert_eq!(order, ["c", "e", "b", "a"]);
}

/// A page with one class, and whether its picture refutes a size that it was told.
struct Page(&'static str, bool);

impl Restylable for Page {
    fn reached_by(&self, restyle: &Restyle) -> bool {
        let names = dui_css::cascade::ElementNames::new("p", None, self.0);
        restyle.change.may_reach(&[names].into())
    }

    fn is_refuted(&self) -> bool {
        self.1
    }

    fn restyled(&self, _: &SheetSwaps) -> Result<(Arc<[u8]>, Value), String> {
        unreachable!("the tests draw")
    }
}

/// The answers when the stylesheet that `b` and `c` loaded as `before` changed from `old`.
fn saved(before: &str, now: &str, old: &str, new: &str) -> ServedAnswers {
    let restyle = Restyle::new(&Arc::from(old), &Arc::from(new));
    let input = inputs(&[("/css", None)]).into_keys().next().expect("input");
    answers(&[("/css", Some(now))]).restyled(input, before, Arc::new(restyle))
}

fn picture(text: &str) -> Result<(Arc<[u8]>, Value), String> {
    Ok((Arc::from(text.as_bytes()), Value::Null))
}

/// The shown screen `a`, and two that were loaded with one stylesheet.
fn styled(refuted: bool) -> Screens {
    let mut screens = screens();
    for (name, class) in [("b", "x"), ("c", "y")] {
        let mut end = outcome(Ok(()), &[("/css", Some("1"))]);
        end.kept = Some(Arc::new(Page(class, refuted)));
        screens.finish(name, end, 5);
    }
    screens
}

#[test]
fn a_new_rule_draws_only_the_screens_with_an_element_for_it() {
    let mut screens = styled(false);
    screens.compare("a", &saved("1", "2", ".x{color:red}", ".x{color:blue}"), 6);
    assert_eq!(condition(&screens, "c"), Condition::Current);
    assert_eq!(condition(&screens, "b"), Condition::Loading);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), false)));
    screens.restyled("b", picture("blue"), 7);
    assert_eq!(condition(&screens, "b"), Condition::Current);
    assert_eq!(screens.model(7).as_deref(), Some(&b"blue"[..]));
    assert_eq!(next(&screens, "a", &[]), None, "its sizes are the same");
    // The next save is compared with the text that both have by now.
    screens.compare("a", &saved("2", "3", ".x{color:blue}", ".y{width:1px}"), 8);
    for name in ["b", "c"] {
        assert_eq!(condition(&screens, name), Condition::Loading, "{name}");
        screens.restyled(name, picture(name), 9);
        assert_eq!(condition(&screens, name), Condition::Current, "{name}");
    }
}

#[test]
fn a_page_with_other_sizes_runs_afresh_when_nothing_else_waits() {
    let mut screens = styled(true);
    let change = || saved("1", "2", ".x{width:1px}", ".x{width:2px}.y{width:2px}");
    screens.compare("a", &change(), 6);
    screens.restyled("b", picture("2"), 7);
    assert_eq!(next(&screens, "a", &[]), Some(("c".to_owned(), false)));
    screens.restyled("c", picture("2"), 8);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
    assert_eq!(condition(&screens, "b"), Condition::Current);
    screens.finish("b", outcome(Ok(()), &[("/css", Some("2"))]), 9);
    assert_eq!(next(&screens, "a", &[]), Some(("c".to_owned(), true)));
}

#[test]
fn what_cannot_be_drawn_with_the_new_stylesheet_loads() {
    let mut screens = styled(false);
    let change = saved("1", "2", ".x{color:red}", ".x{color:blue}");
    screens.compare("a", &change, 6);
    screens.restyled("b", Err("no layout".to_owned()), 7);
    assert_eq!(condition(&screens, "b"), Condition::Loading);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
    // Another changed file, or a page that nobody kept.
    let mut screens = styled(false);
    screens.finish("c", outcome(Ok(()), &[("/css", Some("1"))]), 6);
    let mut both = saved("1", "2", ".x{color:red}", ".x{color:blue}");
    both.now.extend(inputs(&[("/b", Some("2"))]));
    let mut with_b = outcome(Ok(()), &[("/css", Some("1")), ("/b", Some("1"))]);
    with_b.kept = Some(Arc::new(Page("x", false)));
    screens.finish("b", with_b, 7);
    screens.compare("a", &both, 8);
    for name in ["b", "c"] {
        let screen = &screens.known[name];
        assert_eq!(screen.condition, Condition::Loading, "{name}");
        assert!(matches!(screen.job(&both.now), Job::Load), "{name}");
    }
}

#[test]
fn a_save_without_a_word_of_the_server_stands_over_the_shown_screen_only() {
    let mut screens = screens();
    let silence = ("b".to_owned(), "a.css was saved".to_owned());
    screens.note(Some(&silence), 5);
    let news = screens.report(Some(4));
    assert_eq!(news.len(), 1);
    assert_eq!(news[0]["screen"], "b");
    assert_eq!(news[0]["condition"], "silent");
    assert_eq!(news[0]["reason"], "a.css was saved");
    // A reason why the picture is old says more.
    screens.set_condition("b", Condition::Loading, 6);
    assert_eq!(screens.report(Some(5))[0]["condition"], "loading");
    screens.set_condition("b", Condition::Current, 7);
    screens.note(None, 8);
    assert_eq!(screens.report(Some(7))[0]["condition"], "current");
    screens.note(None, 9);
    assert!(screens.report(Some(8)).is_empty(), "nothing new");
}
