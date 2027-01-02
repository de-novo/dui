use super::{
    super::{Cancel, page::TakeStep},
    mistakes::names,
    *,
};
use crate::{
    browserless_expand::StaysOpen, served_words::Variation, silent_save::Saved,
    viewer::hot_reload::ScreenMap,
};
use dui_ports::FollowEnd;
use std::time::Duration;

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

fn taken(names: &[&str]) -> BTreeMap<String, Cancel> {
    let names = names.iter();
    names
        .map(|name| ((*name).to_owned(), Cancel::new()))
        .collect()
}

/// The name of the screen to draw next, and whether it loads.
fn next(screens: &Screens, shown: &str, names: &[&str]) -> Option<(String, bool)> {
    let room = Room::All {
        first_pictures: false,
    };
    let (name, job) = screens.next(shown, &ServedInputs::new(), &taken(names), room)?;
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
        document: None,
        began: Instant::now(),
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
fn a_refused_file_stops_no_screen_whose_program_is_another_one() {
    let mut screens = screens();
    let saved = answers(&[("/b", None), ("/shared", Some("2"))]);
    screens.compare("c", &saved, 5);
    assert_eq!(condition(&screens, "b"), Condition::Loading);
    // It needs the refused one all the same, and is not loaded again for that.
    let mut opened = outcome(Ok(()), &[("/b", None), ("/shared", Some("2"))]);
    opened.refused = inputs(&[("/b", None)]).into_keys().collect();
    screens.finish("b", opened, 6);
    screens.compare("c", &saved, 7);
    let refused = Condition::Failed("The server refuses /b".to_owned());
    assert_eq!(condition(&screens, "b"), refused);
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
fn only_a_page_that_used_up_its_processor_time_ran_out_of_time() {
    let mut screens = screens();
    let slow = "timeout-exceeded: cpu time 10020 ms exceeds the 10000 ms work budget";
    let silent = "timeout-exceeded: wall-clock backstop 60000 ms reached with 5 ms cpu time";
    for (name, reason, limit) in [
        ("a", slow, json!(10000)),
        ("b", silent, Value::Null),
        ("c", "throws", Value::Null),
    ] {
        assert!(!screens.ran_out_of_time(name));
        screens.finish(name, outcome(Err(reason), &[]), 5);
        assert_eq!(screens.ran_out_of_time(name), name == "a", "{reason}");
        let report = screens.report(None);
        let card = report.iter().find(|card| card["screen"] == name);
        assert_eq!(card.expect("the card")["timeLimitMs"], limit);
    }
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

#[test]
fn a_screen_without_a_picture_says_that_its_mistake_is_repaired_and_loads_before_the_rest() {
    let names = ["a", "b", "c", "d"].map(str::to_owned).to_vec();
    let mut screens = Screens::new(names, 1);
    screens.finish("a", outcome(Ok(()), &[("/a", Some("1"))]), 2);
    // `d` came first by chance, and the rest was not loaded yet when somebody saved a mistake.
    screens.finish(
        "d",
        outcome(Err(BROKEN), &[("/d", Some("1")), ("/b", None)]),
        3,
    );
    screens.compare("a", &answers(&[("/b", None), ("/d", Some("1"))]), 4);
    assert_eq!(
        condition(&screens, "d"),
        Condition::Failed(BROKEN.to_owned())
    );
    screens.compare("a", &answers(&[("/b", Some("2")), ("/d", Some("1"))]), 5);
    let news = screens.report(Some(4));
    assert_eq!(news.len(), 1, "{news:?}");
    assert_eq!(
        (&news[0]["screen"], &news[0]["condition"]),
        (&json!("d"), &json!("loading"))
    );
    let mut order = Vec::new();
    while let Some((name, _)) = next(&screens, "a", &[]) {
        screens.finish(&name, outcome(Ok(()), &[]), 6);
        order.push(name);
    }
    assert_eq!(order, ["d", "b", "c"]);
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

    fn renew(&self, _: &std::sync::atomic::AtomicBool) -> Result<(), String> {
        unreachable!("the tests open")
    }

    fn follow(&self, _: StaysOpen, _: bool, _: TakeStep<'_>) -> Result<FollowEnd, String> {
        unreachable!("the tests open")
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
    let note = |note: fn(String) -> Note| ("b".to_owned(), note("a.css was saved".to_owned()));
    screens.note(Some(&note(Note::Opening)), 4);
    assert_eq!(screens.report(Some(3))[0]["condition"], "opening");
    screens.note(Some(&note(Note::Silent)), 5);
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

#[test]
fn a_new_clock_reuses_only_a_picture_with_the_same_finality_and_reason() {
    let mut screens = Screens::new(vec!["a".to_owned()], 1);
    for (revision, partial, reason, number) in [
        (2, false, None, 2),
        (3, false, None, 2),
        (4, true, None, 4),
        (5, true, Some("width 10"), 5),
        (6, true, Some("width 10"), 5),
        (7, true, Some("width 20"), 7),
        (8, true, None, 8),
        (9, false, None, 9),
    ] {
        let now = 1_798_686_306_000_u64 + revision;
        let model = json!({"determinism": {"fixedNow": now}, "text": "same"});
        let times = json!({
            "partial": partial, "layoutRefutes": reason, "updates": {"newer": revision}
        });
        let mut page = outcome(Ok(()), &[]);
        page.picture = Ok((model.to_string().into_bytes().into(), times));
        screens.finish("a", page, revision);
        let card = &screens.report(Some(revision - 1))[0];
        assert_eq!(
            card["condition"],
            if partial { "failed" } else { "current" }
        );
        assert_eq!(card["picture"]["number"], number);
        let times = &card["picture"]["times"];
        assert_eq!(times["partial"], partial);
        assert_eq!(times["layoutRefutes"], json!(reason));
        assert_eq!(times["updates"]["newer"], revision);
    }
}

#[test]
fn the_same_model_gets_a_new_picture_number_when_the_refuted_size_changes() {
    let mut screens = Screens::new(vec!["a".to_owned()], 1);
    let first = "told clientWidth 10.0";
    let next = "told clientWidth 20.0";
    for (revision, refuted, number) in [
        (2, Some(first), 2),
        (3, Some(next), 3),
        (4, Some(next), 3),
        (5, None, 5),
        (6, None, 5),
    ] {
        let times = json!({
            "partial": true, "layoutAgrees": false, "layoutRefutes": refuted, "atMs": revision
        });
        let result = Outcome {
            picture: Ok((Arc::from(&b"{}"[..]), times)),
            ..outcome(Ok(()), &[("/a", Some("1"))])
        };
        screens.finish("a", result, revision);
        let said = &screens.report(Some(revision - 1))[0];
        assert_eq!(said["condition"], "failed");
        assert_eq!(said["picture"]["number"], number);
        assert_eq!(said["picture"]["times"]["layoutRefutes"], json!(refuted));
        let reason = said["reason"].as_str().expect("a reason");
        assert_eq!(reason.contains(first), refuted == Some(first));
        assert_eq!(reason.contains(next), refuted == Some(next));
    }
}

#[test]
fn a_picture_whose_sizes_did_not_agree_is_shown_and_never_called_current() {
    let picture = |times: Value| Outcome {
        picture: Ok((Arc::from(&b"{}"[..]), times)),
        ..outcome(Ok(()), &[("/a", Some("1"))])
    };
    let said = |screens: &Screens| {
        let said = screens.report(None).swap_remove(0);
        (said["condition"].clone(), said["picture"]["number"].clone())
    };
    let open = json!({"partial": true, "layoutRefutes": "told clientWidth 10.0"});
    let mut screens = Screens::new(vec!["a".to_owned()], 1);
    screens.finish("a", picture(open.clone()), 2);
    assert_eq!(said(&screens), (json!("failed"), json!(2)));
    let reason = screens.report(None)[0]["reason"].clone();
    let reason = reason.as_str().expect("a reason");
    assert!(reason.contains("did not agree"), "{reason}");
    let short = "Its scripts read other sizes.\nIt stays until the next save.\n";
    assert!(reason.starts_with(short), "{reason}");
    assert!(reason.contains("told clientWidth 10.0"), "{reason}");
    // An open page and the same files say nothing about its sizes.
    screens.set_condition("a", Condition::Loading, 3);
    assert_eq!(said(&screens), (json!("loading"), json!(2)));
    screens.confirm("a", 4);
    screens.compare("b", &answers(&[("/a", Some("1"))]), 5);
    assert_eq!(said(&screens), (json!("failed"), json!(2)));

    // The same picture is final once its sizes agreed. A viewer asks again for another number.
    screens.finish("a", picture(json!({})), 6);
    assert_eq!(said(&screens), (json!("current"), json!(6)));
    screens.finish("a", picture(json!({})), 7);
    assert_eq!(said(&screens), (json!("current"), json!(6)));
    screens.finish("a", picture(open), 8);
    assert_eq!(said(&screens), (json!("failed"), json!(8)));
}

#[test]
fn a_page_without_its_sizes_stands_there_only_until_the_first_picture() {
    let early = || (Arc::from(&b"early"[..]), json!({"partial": true}));
    let said = |screens: &Screens| {
        let said = screens.report(None).swap_remove(0);
        (said["condition"].clone(), said["picture"]["number"].clone())
    };
    let mut screens = Screens::new(vec!["a".to_owned()], 1);
    let (model, times) = early();
    screens.show_early("a", model, times, 2);
    assert_eq!(said(&screens), (json!("loading"), json!(2)));
    assert_eq!(screens.model(2).as_deref(), Some(&b"early"[..]));
    // Neither a word of the server nor the open page makes it current.
    screens.compare("b", &answers(&[("/a", Some("1"))]), 3);
    screens.confirm("a", 3);
    assert_eq!(said(&screens), (json!("loading"), json!(2)));
    screens.finish("a", outcome(Err("broken"), &[("/a", Some("1"))]), 4);
    assert_eq!(said(&screens), (json!("failed"), json!(2)));

    screens.finish("a", outcome(Ok(()), &[("/a", Some("2"))]), 5);
    assert_eq!(said(&screens), (json!("current"), json!(5)));
    assert!(screens.model(2).is_none());
    // A page that opens again never puts it in the place of a complete picture.
    screens.set_condition("a", Condition::Loading, 6);
    let (model, times) = early();
    screens.show_early("a", model, times, 7);
    assert_eq!(said(&screens), (json!("loading"), json!(5)));
}

#[test]
fn a_page_that_computes_for_long_is_not_called_current() {
    let mut screens = screens();
    screens.set_condition("b", Condition::Current, 4);
    let said = |screens: &Screens, since| {
        let news = screens.report(Some(since));
        let of = |news: &Value| (news["screen"].clone(), news["condition"].clone());
        news.iter().map(of).collect::<Vec<_>>()
    };
    screens.set_computing(Some("b"), 5);
    assert_eq!(said(&screens, 4), [(json!("b"), json!("computing"))]);
    screens.set_computing(Some("b"), 6);
    assert!(said(&screens, 5).is_empty(), "nothing new");
    // What is known to be wrong says more.
    screens.set_condition("b", Condition::Failed("a".to_owned()), 7);
    assert_eq!(said(&screens, 6), [(json!("b"), json!("failed"))]);
    screens.set_condition("b", Condition::Current, 8);
    screens.set_computing(None, 9);
    assert_eq!(said(&screens, 8), [(json!("b"), json!("current"))]);
}

#[test]
fn a_picture_without_the_content_of_an_element_is_not_called_current() {
    let reference = include_str!("../../../../../../fixtures/source-model/model.json");
    let mut model: Value = serde_json::from_str(reference).expect("model");
    let root = &mut model["components"][0]["root"];
    root["tag"] = json!("x-card");
    root["shadowRoot"] = json!({"version": 1, "mode": "open", "slotAssignment": "named",
        "projection": "omitted", "omittedCause": "unsupported"});
    model["diagnostics"] = json!([{"code": "shadow-root-unresolved", "message": "a card"}]);
    let missing = "<x-card>: its content is missing";
    assert_eq!(super::super::undrawn(&model).as_deref(), Some(missing));
    // A model that nobody can read does not count as complete either.
    let unreadable = json!({"diagnostics": model["diagnostics"]});
    assert!(super::super::undrawn(&unreadable).is_some());

    let mut screens = screens();
    let mut drawn = outcome(Ok(()), &[("/b", Some("2"))]);
    // The viewers get the styles of a model in tables.
    let sent = super::super::sent_model(model).expect("sent model");
    assert!(String::from_utf8_lossy(&sent).contains("sharedStyles"));
    let sent: Arc<[u8]> = sent.into();
    drawn.picture = Ok((Arc::clone(&sent), Value::Null));
    screens.finish("b", drawn, 5);
    let said = |screens: &Screens, since| screens.report(Some(since)).swap_remove(0);
    assert_eq!(said(&screens, 4)["condition"], "incomplete");
    assert_eq!(said(&screens, 4)["reason"], missing);
    screens.finish("b", outcome(Ok(()), &[("/b", Some("3"))]), 6);
    assert_eq!(said(&screens, 5)["condition"], "current");
    assert_eq!(said(&screens, 5)["reason"], Value::Null);

    // Sizes that did not agree matter more: the picture is not final. The viewer adds what is
    // missing in it.
    let mut open = outcome(Ok(()), &[("/b", Some("4"))]);
    open.picture = Ok((sent, json!({"partial": true})));
    screens.finish("b", open, 7);
    assert_eq!(said(&screens, 6)["condition"], "failed");
    let reason = said(&screens, 6)["reason"].clone();
    assert!(
        reason
            .as_str()
            .is_some_and(|reason| reason.contains("did not agree"))
    );
}

#[test]
fn a_kept_page_opens_again_while_it_is_right() {
    let is_drawn = |screens: &Screens| screens.kept("b").map(|(_, is_drawn)| is_drawn);
    let mut screens = styled(false);
    assert_eq!(is_drawn(&screens), Some(true));
    assert!(screens.kept("a").is_none(), "nobody kept its page");
    // The picture has other stylesheets than the page was loaded with.
    screens.compare("a", &saved("1", "2", ".x{color:red}", ".x{color:blue}"), 6);
    screens.restyled("b", picture("blue"), 7);
    assert_eq!(is_drawn(&screens), Some(false));
    screens.set_condition("b", Condition::Failed("broken".to_owned()), 8);
    assert_eq!(is_drawn(&screens), None);
    // The page would be told a size that its picture does not have.
    assert_eq!(is_drawn(&styled(true)), None);
}

#[test]
fn a_page_that_comes_to_the_picture_again_makes_it_current() {
    let mut screens = screens();
    screens.set_condition("b", Condition::Loading, 5);
    screens.confirm("b", 6);
    assert_eq!(condition(&screens, "b"), Condition::Current);
    let error = Condition::Failed("broken".to_owned());
    screens.set_condition("b", error.clone(), 7);
    screens.confirm("b", 8);
    assert_eq!(condition(&screens, "b"), error);
}

const BROKEN: &str = "Unexpected token\n[ app/b:3:1 ]\n/home/app/b";

fn hears(screens: &mut Screens, name: &str, message: &str, revision: u64) {
    screens.finish(name, outcome(Err(message), &[]), revision);
}

#[test]
fn what_the_server_says_of_a_file_stands_over_the_screens_that_use_it() {
    let mut screens = screens();
    let broken = answers(&[("/b?t=5", Some("1")), ("/b", None), ("/c", Some("1"))]);
    screens.compare("c", &broken, 5);
    // The server tells every open page, also one that does not use the file.
    hears(&mut screens, "c", BROKEN, 6);
    screens.compare("c", &broken, 7);
    let said = Condition::Failed(BROKEN.to_owned());
    assert_eq!(condition(&screens, "b"), said);
    assert_eq!(condition(&screens, "c"), Condition::Current);
    assert_eq!(condition(&screens, "a"), Condition::Current);
    screens.compare("c", &answers(&[("/b", Some("1")), ("/c", Some("1"))]), 8);
    assert_eq!(condition(&screens, "b"), Condition::Current);
}

#[test]
fn a_shown_screen_that_hears_first_of_a_strange_file_gets_current_again() {
    let mut screens = screens();
    hears(&mut screens, "c", BROKEN, 5);
    screens.compare("c", &answers(&[("/b", None), ("/c", Some("1"))]), 6);
    assert_eq!(condition(&screens, "c"), Condition::Current);
    let said = Condition::Failed(BROKEN.to_owned());
    assert_eq!(condition(&screens, "b"), said);
    // One that uses the file stays old.
    hears(&mut screens, "b", BROKEN, 7);
    screens.compare("b", &answers(&[("/b", None), ("/c", Some("1"))]), 8);
    assert_eq!(condition(&screens, "b"), said);
}

#[test]
fn the_servers_echo_of_a_question_is_no_news() {
    let mut screens = screens();
    let broken = answers(&[("/b", None), ("/c", Some("1"))]);
    hears(&mut screens, "b", BROKEN, 5);
    assert!(!screens.take_echo());
    screens.compare("b", &broken, 6);
    // Asking for the file again makes the server say the same again, to several clients.
    hears(&mut screens, "b", BROKEN, 7);
    assert!(screens.take_echo());
    assert!(screens.report(Some(6)).is_empty());
    // Another mistake is news.
    let other = BROKEN.replace(":3:1", ":9:2");
    hears(&mut screens, "b", &other, 8);
    assert!(!screens.take_echo());
    assert_eq!(condition(&screens, "b"), Condition::Failed(other));
}

#[test]
fn a_screen_that_heard_of_a_strange_mistake_while_it_loaded_loads_again_after_the_repair() {
    let mut screens = screens();
    let changed = |b| answers(&[("/b", b), ("/c", Some("2"))]);
    screens.compare("a", &changed(None), 5);
    let mut covered = outcome(Err(BROKEN), &[("/c", Some("2"))]);
    covered.refused.clear();
    screens.finish("c", covered, 6);
    screens.compare("a", &changed(None), 7);
    assert!(
        next(&screens, "a", &[]).is_none(),
        "not while the mistake stands"
    );
    screens.compare("a", &changed(Some("3")), 8);
    assert_eq!(condition(&screens, "c"), Condition::Loading);
}

#[test]
fn a_message_names_a_file_only_as_a_whole() {
    for message in ["at /srv/app/b:3:1", "app/b", "(/b)", "in /b."] {
        assert!(names(message, "http://host/b?t=1"), "{message}");
    }
    for message in ["/b.tsx:3:1", "/bc", "/b/c", "b", "/b-side"] {
        assert!(!names(message, "http://host/b"), "{message}");
    }
    assert!(names("src/my page.tsx:1:1", "http://host/my%20page.tsx"));
    assert!(!names("anything / at all", "http://host/"));
}

#[test]
fn the_sources_are_needed_when_a_screen_begins_to_have_no_picture() {
    let mut screens = Screens::new(["a", "b"].map(str::to_owned).to_vec(), 1);
    assert!(!screens.take_need());
    screens.finish("a", outcome(Err("no notes"), &[("/a", Some("1"))]), 2);
    assert!(screens.take_need());
    assert!(!screens.take_need(), "each time is told once");
    // A screen that always fails does so after each save.
    screens.finish("a", outcome(Err("no notes"), &[("/a", Some("2"))]), 3);
    assert!(!screens.take_need());
    // A failure keeps the last picture, which no static one replaces.
    screens.finish("b", outcome(Ok(()), &[("/b", Some("1"))]), 4);
    screens.finish("b", outcome(Err("no notes"), &[("/b", Some("2"))]), 5);
    assert!(!screens.take_need());
    screens.set_condition("b", Condition::Current, 6);
    screens.server_gone(7);
    assert!(screens.take_need());
}

#[test]
fn the_screens_follow_the_sources_and_a_new_one_is_drawn_first() {
    let map = |names: &[&str], gone: &[&str]| {
        let mut map = ScreenMap::default();
        let nodes = names.iter();
        map.nodes = nodes
            .map(|name| json!({"id": name, "kind": "screen"}))
            .collect();
        map.gone = gone.iter().map(|name| (*name).to_owned()).collect();
        map
    };
    let mut screens = screens();
    let mut snapshot = crate::viewer::live::Map::default();
    let mut follow = |screens: &mut Screens, names: &[&str], revision| {
        let latest = map(names, &[]);
        let gone = snapshot.take(&latest, revision).expect("changed map");
        screens.follow_map(&latest, &gone, revision);
    };
    follow(&mut screens, &["a", "b", "new"], 5);
    assert_eq!(screens.order, ["a", "b", "new", "c"]);
    let names = |screens: &Screens, since| -> Vec<Value> {
        let report = screens.report(Some(since));
        report
            .iter()
            .map(|screen| screen["screen"].clone())
            .collect()
    };
    assert_eq!(names(&screens, 4), ["new"]);
    screens.set_condition("b", Condition::Loading, 6);
    assert_eq!(next(&screens, "a", &[]), Some(("new".to_owned(), true)));
    assert_eq!(
        next(&screens, "a", &["new"]),
        None,
        "nothing loads beside it"
    );
    let busy = |screens: &Screens| {
        let next = screens.next("a", &ServedInputs::new(), &BTreeMap::new(), Room::Added);
        next.map(|(name, _)| name)
    };
    assert_eq!(busy(&screens), Some("new".to_owned()));
    let way = |screens: &Screens, names: &[&str]| screens.giving_way("a", &taken(names), false);
    assert_eq!(way(&screens, &["b", "c"]), Some("c".to_owned()));
    assert_eq!(way(&screens, &["b", "new"]), None, "it loads already");
    assert_eq!(
        screens.giving_way("a", &taken(&["b", "new"]), true),
        Some("b".to_owned()),
        "an earlier first picture keeps its place"
    );
    assert_eq!(screens.giving_way("a", &taken(&["new"]), true), None);
    let mut drawn = Screens::new(["a", "b", "c"].map(str::to_owned).to_vec(), 1);
    drawn.follow_map(&map(&["a", "b", "new"], &[]), &Default::default(), 5);
    assert_eq!(drawn.first_load("new"), Some(5));
    drawn.finish("new", outcome(Ok(()), &[]), 6);
    assert_eq!(drawn.first_load("new"), None);
    assert_eq!(way(&drawn, &["b", "c"]), None);
    drawn.set_condition("new", Condition::Loading, 7);
    assert_eq!(busy(&drawn), None, "it is one of the others now");

    // An analysis need not know every screen: a router that ran named "c".
    follow(&mut screens, &["a", "b"], 7);
    assert_eq!(screens.order, ["a", "b", "c"]);
    assert!(screens.model(2).is_some(), "the others keep their pictures");
    assert_eq!(names(&screens, 6), [""; 0]);
    assert_eq!(screens.first_load("new"), None);
    follow(&mut screens, &["a", "b", "new"], 8);
    assert_eq!(screens.first_load("new"), Some(8));
}

#[test]
fn the_confirmation_of_a_replaced_address_can_follow_the_picture() {
    let mut screens = Screens::new(vec!["a".to_owned()], 1);
    let loaded = [("/part?v=1", Some("before")), ("/part?v=2", Some("after"))];
    screens.finish("a", outcome(Ok(()), &loaded), 2);
    let checked = [("/part?v=1", Some("after")), ("/part?v=2", Some("after"))];
    screens.compare("a", &answers(&checked), 3);
    assert_eq!(screens.known["a"].inputs, inputs(&loaded[1..]));
    // The next worker report includes its full history even after the
    // address stopped being checked. A later load can use that URL again.
    for (first, expected) in [(false, &loaded[1..]), (true, &loaded[..])] {
        let mut next = inputs(&loaded);
        screens.current_inputs("a", first, &mut next, &ServedInputs::new());
        assert_eq!(next, inputs(expected));
    }
    let mut next = inputs(&loaded);
    screens.current_inputs("a", false, &mut next, &inputs(&checked));
    assert_eq!(next, inputs(&loaded[1..]));
    let different = [("/part?v=1", Some("different"))];
    let mut next = inputs(&different);
    screens.current_inputs("a", false, &mut next, &ServedInputs::new());
    assert_eq!(next, inputs(&different));
}

#[test]
fn a_late_picture_stays_old_until_the_last_one_is_there() {
    let mut screens = screens();
    let number = |screens: &Screens| screens.known["a"].picture.as_ref().map(|it| it.number);
    let old = |screens: &Screens| screens.known["a"].condition == Condition::Loading;
    let late: Arc<[u8]> = Arc::from(&b"late"[..]);
    screens.show_late(
        "a",
        (Arc::clone(&late), json!({"updates": {"newer": 1}})),
        5,
    );
    assert_eq!(number(&screens), Some(5));
    assert!(old(&screens));
    // The server answers as it did for the picture before, which says nothing about this one.
    let same = answers(&[("/a", Some("1")), ("/shared", Some("1"))]);
    for shown in ["a", "b"] {
        screens.compare(shown, &same, 6);
        assert!(old(&screens), "{shown} is shown");
    }
    screens.confirm("a", 7);
    assert!(old(&screens), "another page confirmed it");
    assert_eq!(
        screens.loaded("a"),
        inputs(&[("/a", Some("1")), ("/shared", Some("1"))])
    );
    assert_eq!(next(&screens, "b", &[]), Some(("a".to_owned(), true)));

    // It turns out to be the last one as well.
    let mut last = outcome(Ok(()), &[("/a", Some("2"))]);
    last.picture = Ok((late, json!({"updates": {"newer": 0}})));
    screens.finish("a", last, 8);
    assert!(!old(&screens));
    assert_eq!(number(&screens), Some(5), "it is no other picture");
    let picture = screens.known["a"].picture.as_ref().expect("picture");
    assert_eq!(picture.times["updates"]["newer"], 0);
}

/// A screen `a` and a screen `b` beside the shown `c`, whose documents differ like this from what
/// the server gives now.
fn varied(a: Variation, b: Variation) -> (Screens, ServedAnswers) {
    let mut screens = Screens::new(["a", "b", "c"].map(str::to_owned).to_vec(), 1);
    let mut answers = ServedAnswers::default();
    for (name, variation) in [("a", a), ("b", b), ("c", Variation::Source)] {
        let document = ServedInput {
            url: format!("/{name}"),
            destination: "document".to_owned(),
        };
        let mut drawn = outcome(Ok(()), &[]);
        drawn.inputs = [(document.clone(), Some("1".to_owned()))].into();
        screens.finish(name, drawn, 2);
        if variation != Variation::Request {
            answers.varied.insert((document, "1".to_owned()), variation);
        }
    }
    (screens, answers)
}

fn said(screens: &Screens, name: &str) -> Value {
    let report = screens.report(None);
    let of_it = report.iter().find(|it| it["screen"] == name);
    of_it.expect("the screen")["condition"].clone()
}

#[test]
fn a_document_that_varies_is_old_only_since_a_save() {
    let (mut screens, answers) = varied(Variation::Source, Variation::Unknown);
    let start = Instant::now();
    for revision in 3..6 {
        screens.compare("c", &answers, revision);
        assert_eq!(said(&screens, "a"), "current");
        assert_eq!(said(&screens, "b"), "current");
    }
    let saved = Saved {
        after: start,
        before: start + Duration::from_millis(1),
    };
    screens.saved("c", saved, None, 6);
    assert_eq!(said(&screens, "a"), "loading");
    assert_eq!(said(&screens, "b"), "unbuilt");
    assert_eq!(said(&screens, "c"), "current", "its page hears the server");
    screens.compare("c", &answers, 7);
    assert_eq!(said(&screens, "a"), "loading");
    assert_eq!(said(&screens, "b"), "unbuilt");
}

#[test]
fn a_page_that_nobody_can_compare_is_drawn_once_after_the_first_word_of_the_server() {
    let (mut screens, answers) = varied(Variation::Request, Variation::Unknown);
    let start = Instant::now();
    let after = |seconds: u64| start + Duration::from_secs(seconds);
    screens.compare("c", &answers, 3);
    let saved = Saved {
        after: after(1),
        before: after(2),
    };
    screens.saved("c", saved, None, 4);
    screens.server_answered(after(4));
    screens.server_answered(after(9));
    let mut read_at = |seconds| {
        let document = ServedInput {
            url: "/b".to_owned(),
            destination: "document".to_owned(),
        };
        let mut drawn = outcome(Ok(()), &[]);
        drawn.inputs = [(document, Some("1".to_owned()))].into();
        drawn.began = after(seconds);
        screens.finish("b", drawn, 5);
        screens.compare("c", &answers, 6);
        assert_eq!(said(&screens, "a"), "current");
        said(&screens, "b")
    };
    assert_eq!(
        read_at(3),
        "unbuilt",
        "the server can have had the old text"
    );
    assert_eq!(read_at(5), "current");
}

#[test]
fn a_model_that_only_names_another_time_is_the_same_picture() {
    let model = |now: u64, text: &str| {
        json!({"determinism": {"clockReads": 1, "fixedNow": now, "seed": 7}, "text": text})
            .to_string()
            .into_bytes()
    };
    let known = model(1_798_686_306_000, "at 12:05");
    let same = |other: Vec<u8>| is_same_picture(&known, &other);
    assert!(same(model(1_798_686_306_000, "at 12:05")));
    assert!(same(model(1_798_686_912_345, "at 12:05")));
    assert!(!same(model(1_798_686_912_345, "at 12:15")));
    assert!(!same(model(1_798_686_306_000, "at 12:15")));
    assert!(!same(model(798_686_306_000, "at 12:05")));
    // The page shows such a number itself.
    let shown = |now: u64| json!({"text": now.to_string()}).to_string().into_bytes();
    assert!(!is_same_picture(
        &shown(1_798_686_306_000),
        &shown(1_798_686_912_345)
    ));
}

#[test]
fn a_page_that_read_the_old_text_during_a_long_build_is_drawn_again() {
    let (mut screens, answers) = varied(Variation::Source, Variation::Request);
    let start = Instant::now();
    let after = |seconds: u64| start + Duration::from_secs(seconds);
    let saved = Saved {
        after: start,
        before: after(1),
    };
    screens.saved("c", saved, None, 3);
    let mut read_at = |seconds: u64, word: Option<u64>| {
        let document = ServedInput {
            url: "/a".to_owned(),
            destination: "document".to_owned(),
        };
        let mut drawn = outcome(Ok(()), &[]);
        drawn.inputs = [(document, Some("1".to_owned()))].into();
        drawn.began = after(seconds);
        screens.finish("a", drawn, 4);
        if let Some(word) = word {
            screens.server_answered(after(word));
        }
        screens.compare("c", &answers, 5);
        said(&screens, "a")
    };
    // Nobody has heard of the save yet, and it is long ago.
    assert_eq!(read_at(12, None), "current");
    assert_eq!(read_at(12, Some(15)), "loading");
    assert_eq!(read_at(26, None), "current", "it differs by itself");
}

#[test]
fn a_document_that_changes_without_a_save_draws_its_screen_once_and_then_says_so() {
    let (mut screens, answers) = varied(Variation::Source, Variation::Unknown);
    screens.compare("c", &answers, 3);
    let changed = screens.changed_unsaved("c");
    let urls: Vec<_> = changed
        .iter()
        .map(|(input, _)| input.url.as_str())
        .collect();
    assert_eq!(urls, ["/a"], "nobody can compare the other one");
    let clock = changed
        .iter()
        .cloned()
        .map(|key| (key, Variation::Request))
        .collect();
    screens.draw_unsaved("c", &clock, 4);
    assert_eq!(said(&screens, "a"), "current", "it was a clock");
    screens.draw_unsaved("c", &answers.varied, 5);
    assert_eq!(said(&screens, "a"), "loading");
    // Another look comes before the screen has its turn, and then its load fails.
    screens.compare("c", &answers, 5);
    assert_eq!(said(&screens, "a"), "loading");
    screens.finish("a", outcome(Err("broken"), &[]), 5);
    screens.compare("c", &answers, 5);
    assert_eq!(said(&screens, "a"), "loading");
    // The text of the picture is back before the turn came.
    screens.compare("c", &ServedAnswers::default(), 5);
    assert_eq!(said(&screens, "a"), "current");
    screens.compare("c", &answers, 5);
    screens.draw_unsaved("c", &answers.varied, 5);
    assert_eq!(said(&screens, "a"), "loading", "nothing was drawn yet");

    let draw = |screens: &mut Screens| {
        let mut drawn = outcome(Ok(()), &[]);
        drawn.inputs = changed
            .iter()
            .map(|(input, before)| (input.clone(), Some(before.clone())))
            .collect();
        screens.finish("a", drawn, 6);
    };
    draw(&mut screens);
    screens.compare("c", &answers, 7);
    screens.draw_unsaved("c", &answers.varied, 8);
    assert_eq!(said(&screens, "a"), "unbuilt");
    screens.compare("c", &answers, 9);
    assert_eq!(said(&screens, "a"), "unbuilt");
    assert!(
        screens.changed_unsaved("c").is_empty(),
        "it is said already"
    );

    // The server sends the text of the picture again.
    screens.compare("c", &ServedAnswers::default(), 10);
    assert_eq!(said(&screens, "a"), "current");
    assert_eq!(screens.report(Some(9)).len(), 1);

    // A save starts it anew, also when it is too long ago to be the reason.
    let long_ago = Instant::now()
        .checked_sub(Duration::from_secs(60))
        .expect("a time before");
    let saved = Saved {
        after: long_ago,
        before: long_ago,
    };
    screens.saved("c", saved, None, 11);
    screens.compare("c", &answers, 12);
    screens.draw_unsaved("c", &answers.varied, 13);
    assert_eq!(said(&screens, "a"), "loading");
}

#[test]
fn a_redraw_without_a_save_whose_loads_all_end_early_ends_with_the_notice() {
    let (mut screens, answers) = varied(Variation::Source, Variation::Unknown);
    screens.compare("c", &answers, 3);
    screens.draw_unsaved("c", &answers.varied, 4);
    for load in 1..=3 {
        assert_eq!(said(&screens, "a"), "loading", "load {load}");
        screens.tries("a", load, 0);
        // A look ends it.
        screens.compare("c", &answers, 5);
    }
    assert_eq!(said(&screens, "a"), "unbuilt");
    screens.compare("c", &answers, 6);
    screens.draw_unsaved("c", &answers.varied, 7);
    assert_eq!(said(&screens, "a"), "unbuilt");
}

/// The screen `b` waits for a new stylesheet, and the answers of a save that changed its document.
fn doubted() -> (Screens, ServedAnswers) {
    let mut screens = styled(false);
    let document = ServedInput {
        url: "/b".to_owned(),
        destination: "document".to_owned(),
    };
    let mut drawn = outcome(Ok(()), &[("/css", Some("1"))]);
    drawn.inputs.insert(document.clone(), Some("1".to_owned()));
    drawn.kept = Some(Arc::new(Page("x", false)));
    screens.finish("b", drawn, 5);
    let mut answers = saved("1", "2", ".x{color:red}", ".x{color:blue}");
    answers
        .varied
        .insert((document, "1".to_owned()), Variation::Source);
    (screens, answers)
}

fn save_now(screens: &mut Screens, revision: u64) {
    let now = Instant::now();
    let saved = Saved {
        after: now,
        before: now,
    };
    screens.saved("a", saved, None, revision);
}

#[test]
fn a_changed_document_is_not_current_while_the_save_watcher_catches_up() {
    let (mut screens, answers) = doubted();
    // The server announces both changes before the independent file watch ticks.
    screens.compare("a", &answers, 6);
    assert_eq!(condition(&screens, "b"), Condition::Loading);
    if next(&screens, "a", &[]) == Some(("b".to_owned(), false)) {
        screens.restyled("b", picture("old document with new style"), 7);
    }
    let between = condition(&screens, "b");
    save_now(&mut screens, 8);
    assert_eq!(condition(&screens, "b"), Condition::Loading);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
    screens.finish("b", outcome(Ok(()), &[("/css", Some("2"))]), 9);
    assert_eq!(condition(&screens, "b"), Condition::Current);
    assert_ne!(between, Condition::Current, "old document after restyle");
}

#[test]
fn a_changed_document_loads_although_its_page_waits_for_a_stylesheet() {
    let (mut screens, answers) = doubted();
    save_now(&mut screens, 6);
    screens.compare("a", &answers, 7);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
    screens.finish("b", outcome(Ok(()), &[("/css", Some("2"))]), 8);
    assert_eq!(condition(&screens, "b"), Condition::Current);
    assert_eq!(next(&screens, "a", &[]), None);
}

#[test]
fn a_document_that_changes_while_its_page_gets_a_stylesheet_is_not_called_current() {
    let (mut screens, mut answers) = doubted();
    let varied = std::mem::take(&mut answers.varied);
    screens.compare("a", &answers, 6);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), false)));
    // Meanwhile a save changes the document.
    save_now(&mut screens, 7);
    answers.varied = varied;
    screens.compare("a", &answers, 7);
    screens.restyled("b", picture("blue"), 8);
    assert_eq!(screens.model(8).as_deref(), Some(&b"blue"[..]));
    assert_eq!(condition(&screens, "b"), Condition::Loading);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
    screens.finish("b", outcome(Ok(()), &[("/css", Some("2"))]), 9);
    assert_eq!(condition(&screens, "b"), Condition::Current);
}

#[test]
fn a_pending_stylesheet_does_not_restart_a_failed_saved_redraw() {
    three_failed_redraws(true);
}

#[test]
fn a_document_that_still_differs_does_not_restart_a_failed_saved_redraw() {
    three_failed_redraws(false);
}

fn three_failed_redraws(sheet_changed: bool) {
    let (mut screens, mut observed) = doubted();
    let css = if sheet_changed {
        "2"
    } else {
        let mut same = answers(&[("/css", Some("1"))]);
        same.varied = observed.varied;
        observed = same;
        "1"
    };
    let start = screens.known["b"].began.expect("the first load");
    let at = |seconds| start + Duration::from_secs(seconds);
    let save = |screens: &mut Screens, seconds, revision| {
        let saved = Saved {
            after: at(seconds),
            before: at(seconds + 1),
        };
        screens.saved("a", saved, None, revision);
        screens.compare("a", &observed, revision + 1);
    };
    save(&mut screens, 1, 6);
    assert_eq!(screens.known["b"].waiting.is_empty(), !sheet_changed);
    for load in 1..=3 {
        assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
        screens.tries("b", 1, load);
        let mut failed = outcome(Err("broken"), &[("/css", Some(css))]);
        failed.began = at(2 + load);
        screens.finish("b", failed, 6 + 2 * load);
        assert!(!screens.is_any_loading());
        screens.compare("a", &observed, 7 + 2 * load);
    }
    for revision in 14..=15 {
        assert_eq!(
            condition(&screens, "b"),
            Condition::Failed("broken".to_owned())
        );
        assert_eq!(next(&screens, "a", &[]), None);
        assert!(screens.known["b"].picture.is_some());
        assert_eq!(screens.known["b"].waiting.is_empty(), !sheet_changed);
        screens.compare("a", &observed, revision);
    }

    save(&mut screens, 6, 16);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
    screens.tries("b", 2, 4);
    let mut drawn = outcome(Ok(()), &[("/css", Some(css))]);
    drawn.began = at(8);
    screens.finish("b", drawn, 18);
    screens.compare("a", &observed, 19);
    assert_eq!(condition(&screens, "b"), Condition::Current);
    assert_eq!(next(&screens, "a", &[]), None);
}

#[test]
fn a_shared_stylesheet_changes_before_the_watch_sees_a_save() {
    use super::super::{LiveState, Openness};
    use dui_ports::Words;

    let style = |url: &str| ServedInput {
        url: url.to_owned(),
        destination: "style".to_owned(),
    };
    let document = ServedInput {
        url: "/report".to_owned(),
        destination: "document".to_owned(),
    };
    let page = |digest: &str| {
        let mut page = outcome(Ok(()), &[]);
        page.inputs.insert(style("/app.css"), Some("1".into()));
        page.inputs
            .insert(style("/app.css?t=2"), Some(digest.into()));
        page
    };
    for changes_document in [false, true] {
        let mut state = LiveState::new(vec!["a".into(), "b".into(), "c".into()], 1);
        state.shown = "a".into();
        state.page = Openness::Listening;
        state.turns.see_saves();
        let mut first = page("1");
        first.inputs.remove(&style("/app.css?t=2"));
        state.screens.finish("a", first, 2);
        let mut report = outcome(Ok(()), &[]);
        report.kept = Some(Arc::new(Page("x", false)));
        report.inputs.insert(style("/app.css"), Some("1".into()));
        report.inputs.insert(document.clone(), Some("old".into()));
        state.screens.finish("b", report, 3);
        state
            .screens
            .finish("c", outcome(Ok(()), &[("/other", Some("1"))]), 4);

        // A new address with the old content is still just an echo.
        state.server_heard(Words::New, true);
        assert!(state.finish_selected("a", page("1"), true).is_none());
        state.page_settled(false);
        assert_eq!(said(&state.screens, "b"), "current");
        assert!(state.turns.asked().is_none());

        // A later notification also overlapped our own request, but the response changed.
        state.revision = 6;
        state.server_heard(Words::New, true);
        assert!(state.turns.waits_for_one_look());
        let mut updated = page("2");
        updated.inputs.remove(&style("/app.css?t=2"));
        updated
            .inputs
            .insert(style("/app.css?t=3"), Some("2".into()));
        assert!(state.finish_selected("a", updated, true).is_none());
        state.page_settled(false);
        assert_eq!(said(&state.screens, "b"), "loading");
        assert_eq!(said(&state.screens, "c"), "current");
        let words = state.turns.asked().expect("a look for the new stylesheet");
        assert!(!state.turns.covers_loads(words - 1));
        assert!(!state.turns.are_free(Instant::now()));

        let now = ServedInputs::from([(style("/app.css"), Some("2".into()))]);
        let change = Restyle::new(&Arc::from(".x{color:red}"), &Arc::from(".x{color:blue}"));
        let mut answers = ServedAnswers::of(now).restyled(style("/app.css"), "1", Arc::new(change));
        let variation = if changes_document {
            Variation::Source
        } else {
            Variation::Request
        };
        answers
            .varied
            .insert((document.clone(), "old".into()), variation);
        save_now(&mut state.screens, 7);
        state.screens.compare("a", &answers, 8);
        assert_eq!(
            next(&state.screens, "a", &[]),
            Some(("b".into(), changes_document))
        );
    }
}

#[test]
fn a_new_rule_outside_the_old_document_waits_for_the_document_check() {
    for later in [
        Some(Variation::Source),
        Some(Variation::Request),
        Some(Variation::Unknown),
        None,
    ] {
        let (mut screens, previous) = doubted();
        // The shown page has already received the new sheet. The report
        // still has only .x, so the new .y rule gives it no restyle job.
        assert!(screens.doubt("b", 6));
        let mut answers = saved("1", "2", ".y{color:red}", ".y{color:blue}");
        answers.varied = previous.varied;
        for revision in [7, 8] {
            screens.compare("a", &answers, revision);
            assert_eq!(screens.changed_unsaved("a").len(), 1);
            assert_eq!(said(&screens, "b"), "loading");
            assert_eq!(next(&screens, "a", &["c"]), None);
        }
        if let Some(difference) = later {
            for value in answers.varied.values_mut() {
                *value = difference;
            }
            screens.draw_unsaved("a", &answers.varied, 9);
        } else {
            screens.abandon_checks(9);
        }
        let updates = screens.report(Some(8));
        let report = updates
            .iter()
            .find(|card| card["screen"] == "b")
            .expect("report");
        match later {
            Some(Variation::Source) => {
                assert_eq!(report["condition"], "loading");
                assert_eq!(next(&screens, "a", &["c"]), Some(("b".into(), true)));
            }
            Some(Variation::Request) => {
                assert_eq!(report["condition"], "current");
                assert_eq!(next(&screens, "a", &["c"]), None);
            }
            Some(Variation::Unknown) | None => {
                assert_eq!(report["condition"], "unbuilt");
                assert_eq!(next(&screens, "a", &["c"]), None);
            }
        }
    }
}

#[test]
fn request_ids_do_not_delay_a_stylesheet() {
    let (mut screens, mut answers) = doubted();
    for variation in answers.varied.values_mut() {
        *variation = Variation::Request;
    }
    screens.compare("a", &answers, 6);
    assert!(screens.changed_unsaved("a").is_empty());
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), false)));
    screens.restyled("b", picture("blue"), 7);
    save_now(&mut screens, 8);
    assert_eq!(said(&screens, "b"), "current");
    assert_eq!(next(&screens, "a", &[]), None);
}

#[test]
fn a_clock_leaves_only_the_stylesheet_to_draw() {
    let (mut screens, answers) = doubted();
    screens.compare("a", &answers, 6);
    assert_eq!(next(&screens, "a", &[]), None);
    assert_eq!(screens.changed_unsaved("a").len(), 1);
    let clock = answers
        .varied
        .into_keys()
        .map(|key| (key, Variation::Request))
        .collect();
    screens.draw_unsaved("a", &clock, 7);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), false)));
    screens.restyled("b", picture("blue"), 8);
    assert_eq!(said(&screens, "b"), "current");
    assert_eq!(next(&screens, "a", &[]), None);
}

#[test]
fn the_same_picture_from_an_earlier_restyle_cannot_confirm_a_changed_document() {
    let (mut screens, mut answers) = doubted();
    let varied = std::mem::take(&mut answers.varied);
    screens.compare("a", &answers, 6);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), false)));
    answers.varied = varied;
    screens.compare("a", &answers, 7);
    screens.restyled("b", picture("{}"), 8);
    assert_eq!(said(&screens, "b"), "loading");
    screens.draw_unsaved("a", &answers.varied, 9);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
    screens.finish("b", outcome(Ok(()), &[("/css", Some("2"))]), 10);
    assert_eq!(said(&screens, "b"), "current");
    assert_eq!(next(&screens, "a", &[]), None);
}

#[test]
fn an_inconclusive_reply_cannot_confirm_the_document_of_a_new_stylesheet() {
    let (mut screens, mut answers) = doubted();
    screens.compare("a", &answers, 6);
    assert_eq!(next(&screens, "a", &[]), None);
    for difference in answers.varied.values_mut() {
        *difference = Variation::Unknown;
    }
    screens.draw_unsaved("a", &answers.varied, 7);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), false)));
    screens.restyled("b", picture("blue"), 8);
    assert_eq!(said(&screens, "b"), "unbuilt");
    assert_eq!(next(&screens, "a", &[]), None);
    save_now(&mut screens, 9);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
}

#[test]
fn a_lost_document_check_releases_the_stylesheet_with_a_notice() {
    let (mut screens, answers) = doubted();
    screens.compare("a", &answers, 6);
    screens.abandon_checks(7);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), false)));
    screens.restyled("b", picture("blue"), 8);
    assert_eq!(said(&screens, "b"), "unbuilt");
    assert_eq!(next(&screens, "a", &[]), None);
    save_now(&mut screens, 9);
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
}

#[test]
fn a_pending_stylesheet_cannot_extend_an_unsaved_redraw() {
    let (mut screens, answers) = doubted();
    screens.compare("a", &answers, 6);
    screens.draw_unsaved("a", &answers.varied, 7);
    // A declined reservation has not begun a load.
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
    screens.compare("a", &answers, 8);
    for load in 1..=3 {
        assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), true)));
        screens.tries("b", 1, load);
        screens.finish(
            "b",
            outcome(Err("broken"), &[("/css", Some("2"))]),
            8 + 2 * load,
        );
        screens.compare("a", &answers, 9 + 2 * load);
    }
    assert_eq!(next(&screens, "a", &[]), Some(("b".to_owned(), false)));
    screens.restyled("b", picture("blue"), 16);
    assert_eq!(said(&screens, "b"), "unbuilt");
    assert_eq!(next(&screens, "a", &[]), None);
}
