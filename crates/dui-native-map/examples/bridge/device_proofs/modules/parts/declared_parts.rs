//! Declared styles of states, parts and children count only where they show.
use super::*;

fn facts(items: &[(&str, V, V)]) -> V {
    items
        .iter()
        .map(|(path, value, more)| {
            let from = json!({"syntax":"inline","text":"chip","location":main_dart()});
            let mut fact = json!({"platform":"Flutter","path":path,"value":value,"from":from});
            for (key, value) in more.as_object().expect("more members") {
                fact[key] = value.clone();
            }
            fact
        })
        .collect()
}
fn element(kind: &str, given: V, fact: (&str, V, V)) -> V {
    tree(
        json!({"platform":"flutter","type":kind,"arguments":given,"facts":facts(&[fact]),
            "location":main_dart()}),
        convert(),
    )
}
fn properties(node: &V) -> V {
    each(&optional(node, "style"), "property")
}
fn reasons(node: &V) -> V {
    each(&optional(node, "unresolvedStyle"), "reason")
}
fn text_color(more: V) -> (&'static str, V, V) {
    ("painting.TextStyle.color", json!(RED), more)
}

#[test]
fn the_style_of_a_state_counts_while_the_control_is_in_it() {
    let button = |pressed: V| {
        element(
            "material.TextButton",
            json!({"onPressed":pressed}),
            text_color(json!({"state":"disabled"})),
        )
    };
    let rows = run(vec![
        button(V::Null),
        button(json!(true)),
        element(
            "material.Switch",
            json!({"value":true,"onChanged":true}),
            text_color(json!({"state":"selected"})),
        ),
    ]);
    let shown = |row: &V| (properties(value(row)), reasons(value(row)));
    assert_eq!(shown(&rows[0]), (json!(["color"]), json!([])));
    assert_eq!(shown(&rows[1]), (json!([]), json!([])));
    assert_eq!(shown(&rows[2]).0, json!(["color"]));
}

#[test]
fn the_style_of_a_part_of_a_control_is_reported_while_the_part_shows_it() {
    let film = |state| {
        element(
            "widgets.RawMagnifier",
            json!({}),
            text_color(json!({"on":"film","state":state})),
        )
    };
    let rows = run(vec![
        element(
            "material.PopupMenuButton",
            json!({}),
            ("material.PopupMenuButton.color", json!(RED), json!({})),
        ),
        film("pressed"),
        film("dragged"),
    ]);
    assert_eq!(properties(value(&rows[0])), json!([]));
    assert_eq!(
        reasons(value(&rows[0])),
        json!(["The background of menu of material.PopupMenuButton has no place in the model"])
    );
    assert_eq!(reasons(value(&rows[1])), json!([]));
    assert_eq!(
        reasons(value(&rows[2])),
        json!([
            "The color of film in the state dragged of widgets.RawMagnifier has no place in the model"
        ])
    );
}

#[test]
fn the_style_of_a_chosen_item_is_reported_although_the_control_itself_is_not_chosen() {
    let day = |state| {
        element(
            "material.DatePickerDialog",
            json!({}),
            text_color(json!({"on":"day","state":state})),
        )
    };
    let rows = run(vec![
        day("selected"),
        day("hovered"),
        element(
            "material.BottomNavigationBar",
            json!({"items":[]}),
            text_color(json!({"on":"label","state":"selected"})),
        ),
    ]);
    assert_eq!(
        reasons(value(&rows[0])),
        json!([
            "The color of day in the state selected of material.DatePickerDialog has no place in the model"
        ])
    );
    assert_eq!(reasons(value(&rows[1])), json!([]));
    assert_eq!(
        reasons(value(&rows[2])),
        json!([
            "The color of label in the state selected of material.BottomNavigationBar has no place in the model"
        ])
    );
}

#[test]
fn a_container_gives_its_children_the_size_that_it_declares_for_them() {
    let holder = |kind: &str, fact, children: V| {
        tree(
            json!({"platform":"flutter","type":kind,"facts":facts(&[fact]),"children":children,
                "location":main_dart()}),
            convert(),
        )
    };
    let boxed = |child: V| {
        holder(
            "widgets.FractionallySizedBox",
            (
                "widgets.FractionallySizedBox.widthFactor",
                json!(0.5),
                json!({}),
            ),
            json!([child]),
        )
    };
    let rows = run(vec![
        boxed(json!({"type":"widgets.SizedBox"})),
        holder(
            "widgets.Table",
            (
                "painting.BoxDecoration.color",
                json!(RED),
                json!({"on":"row-2"}),
            ),
            json!([{"type":"widgets.TableRow"},{"type":"widgets.TableRow"}]),
        ),
        boxed(json!("A")),
    ]);
    let sized = value(&rows[0]);
    let style = &sized["children"][0]["style"];
    assert_eq!(each(style, "property"), json!(["width"]));
    assert_eq!(style[0]["value"]["value"], 50);
    assert_eq!(member(sized, "unresolvedStyle"), undefined());
    let of_rows: V = list(&value(&rows[1])["children"])
        .iter()
        .map(properties)
        .collect();
    assert_eq!(of_rows, json!([[], ["background"]]));
    let reason = &value(&rows[2])["unresolvedStyle"][0]["reason"];
    assert!(
        reason
            .as_str()
            .expect("a reason")
            .starts_with("The width of child of widgets.FractionallySizedBox has no place"),
        "{reason}"
    );
}
