//! The lists that a field and a combo box of GTK open, and a window that fills the screen.
use super::*;

fn shown(kind: &str, given: V) -> V {
    tree(root("gtk", "app", widget(kind, given)), quiet())
}
fn list_of(node: &V) -> Option<&V> {
    children(node)
        .iter()
        .find(|one| one["tag"] == "overlay")
        .map(|overlay| &children(overlay)[0])
}
fn text_in(node: &V) -> String {
    if at(node, "parts").is_some() {
        return said(node).into();
    }
    let texts: Vec<_> = children(node).iter().map(text_in).collect();
    texts.join(",")
}
/// The text and the states of each row.
fn rows_of(node: &V) -> V {
    children(list_of(node).expect("an open list"))
        .iter()
        .map(|row| {
            got(row, "control");
            let mut found = vec![json!(text_in(row))];
            found.extend_from_slice(items(row, "control.state"));
            json!(found)
        })
        .collect()
}
fn store(rows: &[&[&str]]) -> V {
    let rows: Vec<_> = rows.iter().map(|row| json!({"values":row})).collect();
    widget("GtkListStore", json!({"rows":rows}))
}
fn entry(text: &str, completion: V) -> V {
    let names = store(&[&["Alpha"], &["Beta"], &["Alps"], &["Metal"]]);
    let completion = with(json!({"model":names,"text-column":0}), completion);
    shown(
        "GtkEntry",
        json!({"text":text,"completion":widget("GtkEntryCompletion", completion)}),
    )
}

#[test]
fn the_list_below_an_entry_has_the_rows_that_begin_with_its_text() {
    let [shown] = made([entry("al", json!({"isPopupShowing":true}))]);
    assert_eq!(rows_of(&shown), json!([["Alpha"], ["Alps"]]));
    let list = list_of(&shown).expect("a list");
    assert_eq!(got(list, "control.kind"), "menu");
    assert_eq!(got(list, "control.variant"), "completion");
    assert_eq!(open(&shown), Vec::<&str>::new());
}

#[test]
fn a_completion_that_is_not_open_says_nothing() {
    let [closed] = made([entry("al", json!({"popup-single-match":false}))]);
    assert_eq!(list_of(&closed), None);
    assert_eq!(open(&closed), Vec::<&str>::new());
}

#[test]
fn a_function_of_the_app_decides_which_rows_match_once_its_result_is_known() {
    let result = json!({"result":[false,true,false,true]});
    let [chosen, unknown, none] = made([
        entry("al", json!({"isPopupShowing":true,"match-func":result})),
        entry("al", json!({"isPopupShowing":true,"match-func":"matches"})),
        entry("zz", json!({"isPopupShowing":true})),
    ]);
    assert_eq!(rows_of(&chosen), json!([["Beta"], ["Metal"]]));
    assert_says(open(&unknown)[0], "match-func");
    assert_says(open(&none)[0], "No row");
}

#[test]
fn the_list_of_a_combo_box_marks_the_active_row() {
    let combo = |shows: bool| {
        let cell = json!({"type":"GtkCellRendererText","attributes":{"text":1}});
        shown(
            "GtkComboBox",
            json!({"model":store(&[&["t","Tea"],&["m","Milk"]]),"id-column":0,"active-id":"m","cells":[cell],"popup-shown":shows}),
        )
    };
    let [shown, closed] = made([combo(true), combo(false)]);
    assert_eq!(rows_of(&shown), json!([["Tea"], ["Milk", "hovered"]]));
    assert_eq!(list_of(&closed), None);
}

#[test]
fn a_window_that_fills_the_screen_says_so_to_the_buttons_in_its_bar() {
    let window = |given| {
        let bar = widget(
            "GtkHeaderBar",
            json!({"decoration-layout":":maximize,close"}),
        );
        shown("GtkWindow", with(json!({"titlebar":bar}), given))
    };
    let [maximized, plain, full] = made([
        window(json!({"maximized":true})),
        window(json!({})),
        window(json!({"fullscreened":true})),
    ]);
    let numbers = |window: &V| {
        let buttons = children(&children(window)[0]).last().expect("buttons");
        [
            at(window, "control.numbers").cloned(),
            at(buttons, "control.numbers").cloned(),
        ]
    };
    assert_eq!(
        numbers(&maximized),
        [
            Some(json!({"maximized":1})),
            Some(json!({"without-minimize":1,"maximized":1}))
        ]
    );
    assert_eq!(numbers(&plain), [None, Some(json!({"without-minimize":1}))]);
    assert_eq!(numbers(&full)[0], Some(json!({"fullscreen":1})));
}
