//! Parts of Flutter controls that exist once for each state: days, numbers, rows and steps.
use super::*;

#[test]
fn the_days_of_a_calendar_take_the_colors_for_their_own_state() {
    let given = json!({"initialDate":{"year":2024,"month":5,"day":14}});
    let rows = run(vec![
        built(
            "CalendarDatePicker",
            given.clone(),
            json!([
                ["DatePickerThemeData.dayForegroundColor", BLUE],
                ["DatePickerThemeData.dayForegroundColor", RED, "selected"]
            ]),
        ),
        built(
            "CalendarDatePicker",
            json!({}),
            json!([["DatePickerThemeData.todayForegroundColor", RED]]),
        ),
        built(
            "DateRangePickerDialog",
            given,
            json!([["DatePickerThemeData.dayForegroundColor", BLUE]]),
        ),
    ]);
    assert_eq!(
        last(value(&rows[0])),
        json!({"day":"#0000ffff","closed-day":"#0000ffff","chosen-day":"#ff0000ff"})
    );
    // Today has colors of its own, also for its edge.
    let today = said(value(&rows[1]));
    assert!(today.iter().any(|one| one == "today color #ff0000ff"));
    assert!(
        today
            .iter()
            .any(|one| one == "today outlineColor #ff0000ff")
    );
    // Of a range only the two ends follow the theme.
    assert_eq!(
        last(value(&rows[2])),
        json!({"chosen-day":"#0000ffff","chosen-today":"#0000ffff"})
    );
}

#[test]
fn a_state_of_a_day_that_the_table_does_not_know_is_reported_and_is_none_of_the_calendar() {
    let rows = run(vec![built(
        "CalendarDatePicker",
        json!({}),
        json!([["DatePickerThemeData.todayForegroundColor", RED, "disabled"]]),
    )]);
    let today = value(&rows[0]);
    assert_eq!(member(&today["control"], "parts"), undefined());
    let open = today["unresolvedStyle"].to_string();
    assert!(open.contains("has no place in the model"), "{open}");
}

#[test]
fn the_clock_tells_the_chosen_number_and_the_box_that_it_sets_from_the_others() {
    let rows = run(vec![built(
        "TimePickerDialog",
        json!({"initialTime":{"hour":10,"minute":8}}),
        json!([
            ["TimePickerThemeData.dialTextColor", BLUE],
            ["TimePickerThemeData.dialTextColor", RED, "selected"],
            ["TimePickerThemeData.hourMinuteTextColor", BLUE]
        ]),
    )]);
    assert_eq!(
        last(value(&rows[0])),
        json!({"separator":"#0000ffff","dial-number":"#0000ffff",
            "chosen-dial-number":"#ff0000ff","time-field":"#0000ffff",
            "chosen-time-field":"#0000ffff"})
    );
}

#[test]
fn the_color_of_a_progress_indicator_is_that_of_its_line_and_not_of_the_track() {
    let kinds = ["LinearProgressIndicator", "CircularProgressIndicator"];
    let rows = run(kinds
        .iter()
        .map(|kind| {
            built(
                kind,
                json!({"value":0.4}),
                json!([
                    [format!("{kind}.color"), RED],
                    [format!("{kind}.backgroundColor"), BLUE]
                ]),
            )
        })
        .collect());
    for (kind, row) in kinds.iter().zip(&rows) {
        let line = value(row);
        assert_eq!(
            last(line),
            json!({"active-track":"#ff0000ff","track":"#0000ffff"}),
            "{kind}"
        );
        assert_eq!(member(line, "unresolvedStyle"), undefined(), "{kind}");
    }
}

#[test]
fn a_chip_to_choose_is_off_without_its_callback() {
    let chip = |kind, on: V| built(kind, json!({"label":"A","onSelected":on}), json!([]));
    let rows = run(vec![
        chip("FilterChip", V::Null),
        chip("ChoiceChip", V::Null),
        chip("FilterChip", json!(true)),
    ]);
    let states = |row: &V| optional(&value(row)["control"], "state");
    assert_eq!(states(&rows[0]), json!(["disabled"]));
    assert_eq!(states(&rows[1]), json!(["disabled"]));
    assert_eq!(states(&rows[2]), json!([]));
}

#[test]
fn what_a_table_says_of_its_rows_reaches_each_row_by_whether_it_holds_the_titles() {
    let cell = |text| json!([{"type":"material.DataCell","arguments":{"child":text}}]);
    let table = |inputs| {
        built(
            "DataTable",
            json!({
                "columns":[{"type":"material.DataColumn","arguments":{"label":"A"}}],
                "rows":[
                    {"type":"material.DataRow","arguments":{"cells":cell("x")}},
                    {"type":"material.DataRow","arguments":{"selected":true,"cells":cell("y")}}
                ]
            }),
            inputs,
        )
    };
    let styles = |table: &V| -> Vec<V> {
        list(&table["children"])
            .iter()
            .map(|row| {
                let mut found = json!({});
                for part in list(&optional(&row["control"], "parts")) {
                    for one in list(&part["style"]) {
                        let name = one["property"].as_str().expect("a property");
                        found[name] = member(&one["value"], "value");
                    }
                }
                found
            })
            .collect()
    };
    let rows = run(vec![
        table(json!([
            ["DataTable.headingRowHeight", dp(40)],
            ["DataTable.dataRowColor", RED],
            ["DataTable.dataRowColor", BLUE, "selected"],
            ["DataTable.dividerThickness", dp(3)]
        ])),
        table(json!([["DataTable.horizontalMargin", dp(30)]])),
    ]);
    assert_eq!(
        styles(value(&rows[0])),
        [
            json!({"height":40}),
            json!({"background":"#ff0000ff","borderBottomWidth":3}),
            json!({"background":"#0000ffff","borderBottomWidth":3})
        ]
    );
    assert_eq!(member(value(&rows[0]), "unresolvedStyle"), undefined());
    let wide = value(&rows[1]);
    assert_eq!(member(wide, "style"), undefined());
    assert_eq!(styles(wide)[1], json!({"paddingStart":30,"paddingEnd":30}));
}

#[test]
fn a_stepper_gives_its_lines_and_circles_to_its_steps_by_whether_each_is_active() {
    let step = |title, active: bool| json!({"type":"material.Step","arguments":{"title":title,"isActive":active}});
    let rows = run(vec![built(
        "Stepper",
        json!({"currentStep":0,"steps":[step("A", true), step("B", false)]}),
        json!([
            ["Stepper.connectorColor", BLUE],
            ["Stepper.connectorColor", RED, "selected"],
            ["Stepper.connectorThickness", 3]
        ]),
    )]);
    let stepper = value(&rows[0]);
    assert_eq!(stepper["control"]["numbers"]["connector-width"], 3);
    assert_eq!(
        last(&stepper["children"][0]),
        json!({"connector":"#0000ffff","chosen-connector":"#ff0000ff","icon":"#ff0000ff"})
    );
    assert_eq!(
        last(&stepper["children"][1]),
        json!({"connector":"#0000ffff","chosen-connector":"#ff0000ff","icon":"#0000ffff"})
    );
}

#[test]
fn the_dot_at_the_end_of_a_progress_bar_has_a_color_and_a_radius_of_its_own() {
    let rows = run(vec![built(
        "LinearProgressIndicator",
        json!({"value":0.4,"year2023":false}),
        json!([
            ["LinearProgressIndicator.color", BLUE],
            ["LinearProgressIndicator.stopIndicatorColor", RED],
            ["LinearProgressIndicator.stopIndicatorRadius", 1]
        ]),
    )]);
    let bar = value(&rows[0]);
    assert_eq!(
        last(bar),
        json!({"active-track":"#0000ffff","end-mark":"#ff0000ff"})
    );
    assert_eq!(bar["control"]["numbers"]["stop-radius"], 1);
}
