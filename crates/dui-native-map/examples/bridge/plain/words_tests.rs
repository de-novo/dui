//! A speaker with the installed words, asked as the screens ask it.
use super::*;
use serde_json::{Value as Json, json};

fn rules() -> Value {
    let file = include_str!("../../../../../rules/input/content/flutter-words.v1.json");
    let file: Json = serde_json::from_str(file).expect("the word rules");
    Value::of(&file["platforms"]["flutter"]["words"])
}
fn part(owner: &Value, path: &str) -> Value {
    let owner = std::slice::from_ref(owner);
    scope(owner, |args| {
        value(path.split('.').fold(args[0], Js::field))
    })
}
struct Speaker {
    all: Value,
    screen: Value,
}
impl Speaker {
    fn new(environment: &Json) -> Self {
        let screen = Value::of(&json!({}));
        let given = [Value::of(environment), screen.clone(), rules()];
        let all = word("speakerAt", &given).expect("a speaker");
        Self { all, screen }
    }
    fn ask(&self, name: &str, args: &Json) -> Result<Value, String> {
        let args: Vec<_> = args
            .as_array()
            .expect("arguments")
            .iter()
            .map(marked)
            .collect();
        call(&part(&self.all, name), &args)
    }
    fn say(&self, args: &Json) -> Json {
        self.ask("say", args).expect("a word").json()
    }
}

#[test]
fn a_word_marks_its_screen_with_the_language_that_it_came_from() {
    let own = json!({"material.okButtonLabel":"Done","material.size":"$a of $b, $"});
    let german = Speaker::new(&json!({"locale":"de_AT","words":own}));
    assert_eq!(german.say(&json!(["material.okButtonLabel"])), "Done");
    let sizes = json!(["material.size", {"a":1,"b":null}]);
    assert_eq!(german.say(&sizes), "1 of $b, $");
    assert_eq!(german.screen.json(), json!({}));
    assert_eq!(
        german.say(&json!(["material.cancelButtonLabel"])),
        "Abbrechen"
    );
    let marked = json!({"language":{"language":"de-AT","source":"state"}});
    assert_eq!(german.screen.json(), marked);
    let known = german.ask("isKnown", &json!(["material.none"]));
    assert_eq!(known.map(|known| known.json()), Ok(json!(true)));
    assert_eq!(german.say(&json!(["material.none"])), "");

    let usual = Speaker::new(&json!({}));
    let known = usual.ask("isKnown", &json!(["material.okButtonLabel"]));
    assert_eq!(known.map(|known| known.json()), Ok(json!(false)));
    assert_eq!(usual.say(&json!(["material.okButtonLabel"])), "OK");
    assert_eq!(usual.screen.json()["language"]["source"], "default");
}

#[test]
fn a_timer_counts_its_words_when_they_are_asked_for() {
    let speaker = Speaker::new(&json!({"locale":"de"}));
    let dates = speaker.ask("dates", &json!([["cupertino", "time-picker"]]));
    let dates = dates.expect("dates");
    let hour = part(&dates, "words.timer.hour");
    let said = |number: f64| call(&hour, &[Value::Number(number)]).map(|said| said.json());
    let forms = [0., 1., 2., 21.].map(|number| said(number).expect("a word"));
    assert_eq!(forms, ["Stunden", "Stunde", "Stunden", "Stunden"]);
    let failed = said(0.5).err();
    assert_eq!(
        failed.as_deref(),
        Some("the plural of 0.5 in de is not recorded")
    );
    let widest = part(&dates, "words.timer.widest.hour").json();
    assert_eq!(widest, "Stunde\nStunden");
}

#[test]
fn the_words_of_a_date_dialog_lead_to_its_errors() {
    let words = json!({"material.invalidDateFormatLabel":"No date"});
    let speaker = Speaker::new(&json!({"locale":"de","words":words}));
    let dates = speaker.ask("dates", &json!([["flutter", "date-picker"]]));
    let dates = dates.expect("dates");
    assert_eq!(part(&dates, "locale").json(), "de-u-ca-gregory-nu-latn");
    // Material counts the days from 1 for Sunday.
    assert_eq!(part(&dates, "weekStart").json(), 2);
    let control = Value::of(
        &json!({"platform":"flutter","look":"flutter","kind":"date-picker","locale":"de"}),
    );
    let given = Value::of(&json!({"mode":"input","entered":["soon"]}));
    scope(&[given.clone(), dates], |args| {
        set(args[0], text("words"), args[1].field("words"))
    });
    let shown = date("calendarFacts", &[control, given])
        .expect("facts")
        .json();
    assert_eq!(shown["slots"]["supporting-text"], json!(["No date"]));
}

#[test]
fn what_cannot_be_said_is_an_error() {
    let words = json!({"material.okButtonLabel":5,"cupertino.timerPickerHourLabels":7});
    let speaker = Speaker::new(&json!({"locale":"de","words":words}));
    let failed = speaker.ask("say", &json!(["material.okButtonLabel"])).err();
    assert_eq!(
        failed.as_deref(),
        Some("TypeError: text.replaceAll is not a function")
    );
    let failed = speaker
        .ask("dates", &json!([["cupertino", "time-picker"]]))
        .err();
    assert_eq!(failed.as_deref(), Some("TypeError: values is not iterable"));
    let speaker = Speaker::new(&json!({"locale":"xx"}));
    let failed = speaker
        .ask("dates", &json!([["cupertino", "time-picker"]]))
        .err();
    assert_eq!(
        failed.as_deref(),
        Some("the plurals of xx are not recorded")
    );
    let failed = word("shout", &[]).err();
    assert_eq!(
        failed.as_deref(),
        Some("Error: shout is no operation of the converters")
    );
}

#[test]
fn an_argument_that_holds_itself_is_an_error() {
    let speaker = Speaker::new(&json!({"locale":"de"}));
    let kind = "cupertino.CupertinoTextSelectionToolbarButton";
    let node = Value::of(&json!({"type":kind,"arguments":{}}));
    let failed = scope(std::slice::from_ref(&node), |args| {
        set(args[0].field("arguments"), text("buttonItem"), args[0]);
        let failed = call(&part(&speaker.all, "complete"), &[value(args[0])]).err();
        // Break the ring, or it would stay in memory.
        set(args[0].field("arguments"), text("buttonItem"), NONE);
        failed
    });
    assert_eq!(
        failed.as_deref(),
        Some("RangeError: Maximum call stack size exceeded")
    );
}
