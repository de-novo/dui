//! Which tooltip of a Flutter widget shows, and where it stands.
use super::*;

/// The kinds of the controls that a widget draws, what it leaves open and where a tooltip stands.
#[derive(Debug, PartialEq)]
struct Drawn {
    kinds: Vec<V>,
    numbers: Option<V>,
    open: Vec<String>,
    gaps: Option<[Option<V>; 2]>,
}
impl Drawn {
    fn has_tooltip(&self) -> bool {
        assert_ne!(self.kinds.len(), 0);
        self.kinds.contains(&json!("tooltip"))
    }
}
fn gaps(top: Option<i32>, bottom: Option<i32>) -> Option<[Option<V>; 2]> {
    Some([top, bottom].map(|gap| gap.map(V::from)))
}
fn drawn<const N: usize>(widgets: [V; N]) -> [Drawn; N] {
    made(widgets.map(|widget| tree(root("flutter", "main.dart", widget), quiet()))).map(|root| {
        let nodes = nodes(&root);
        let value = |node, name| styled(node, name).and_then(|value| at(value, "value"));
        let place = nodes
            .iter()
            .find(|node| value(node, "position").is_some_and(|at| at == "absolute"));
        let tooltip = nodes.iter().find(|node| is_kind(node, "tooltip"));
        Drawn {
            kinds: nodes
                .iter()
                .filter(|node| at(node, "control").is_some())
                .map(|node| got(node, "control.kind").clone())
                .collect(),
            numbers: tooltip.and_then(|node| at(node, "control.numbers").cloned()),
            open: open(&root).into_iter().map(String::from).collect(),
            gaps: place
                .map(|node| ["marginTop", "marginBottom"].map(|name| value(node, name).cloned())),
        }
    })
}
fn button() -> V {
    widget("material.FilledButton", json!({"child":"Save"}))
}
fn nothing() -> Vec<String> {
    vec![]
}

#[test]
fn a_tooltip_that_does_not_show_leaves_the_widget_alone() {
    let icon = |more| widget("material.IconButton", with(json!({"icon":"+"}), more));
    let tooltip = widget(
        "material.Tooltip",
        json!({"message":"Save the page","child":button()}),
    );
    let [tip, alone, named, hidden, plain] = drawn([
        tooltip,
        button(),
        icon(json!({"tooltip":"Add"})),
        icon(json!({"tooltip":"Add","isTooltipVisible":false})),
        icon(json!({})),
    ]);
    assert_eq!(tip, alone);
    assert_eq!(named.kinds, ["icon-button"]);
    assert_eq!(hidden, plain);
}

#[test]
fn a_tooltip_that_shows_stands_24_below_the_middle_of_its_widget_or_where_the_application_says() {
    let shown = |more| {
        let own = json!({"message":"Save the page","child":button(),"isTooltipVisible":true});
        widget("material.Tooltip", with(own, more))
    };
    let [usual, above] = drawn([
        shown(json!({})),
        shown(json!({"verticalOffset":30,"preferBelow":false})),
    ]);
    assert_eq!(usual.kinds, ["button", "tooltip"]);
    assert_eq!(usual.gaps, gaps(Some(24), None));
    assert_eq!(usual.open, nothing());
    assert_eq!(above.gaps, gaps(None, Some(30)));
}

#[test]
fn a_tooltip_follows_the_themes_around_it_and_the_platform_that_the_theme_names() {
    let tips = widget("material.TooltipThemeData", json!({"verticalOffset":12}));
    let theme = widget(
        "material.ThemeData",
        json!({"platform":"TargetPlatform.windows","tooltipTheme":tips}),
    );
    let home = widget(
        "material.IconButton",
        json!({"icon":"+","tooltip":"Add","isTooltipVisible":true}),
    );
    let [app] = drawn([widget(
        "material.MaterialApp",
        json!({"theme":theme,"home":home}),
    )]);
    assert_eq!(app.gaps, gaps(Some(12), None));
    assert_eq!(app.numbers, Some(json!({"small":1})));
    assert_eq!(app.open, nothing());
}

#[test]
fn no_tooltip_shows_where_the_application_switches_them_off() {
    let tooltip = widget(
        "material.Tooltip",
        json!({"message":"Save","child":button(),"isTooltipVisible":true}),
    );
    let [off] = drawn([widget(
        "material.TooltipVisibility",
        json!({"visible":false,"child":tooltip}),
    )]);
    assert_eq!(off.kinds, ["button"]);
}

#[test]
fn the_tooltip_of_an_entry_stands_in_the_place_that_its_look_has_for_it() {
    let segment = |more| {
        let own = json!({"value":1,"label":"One"});
        let segment = widget("material.ButtonSegment", with(own, more));
        widget(
            "material.SegmentedButton",
            json!({"segments":[segment],"selected":[1]}),
        )
    };
    // A destination says its label when it has no other words, and nothing with empty ones.
    let bar = |more| {
        let own = json!({"icon":"+","label":"Home","isTooltipVisible":true});
        let home = widget("material.NavigationDestination", with(own, more));
        widget(
            "material.NavigationBar",
            json!({"selectedIndex":0,"destinations":[home]}),
        )
    };
    let [shown, hidden, label, empty] = drawn([
        segment(json!({"tooltip":"First","isTooltipVisible":true})),
        segment(json!({"tooltip":"First"})),
        bar(json!({})),
        bar(json!({"tooltip":""})),
    ]);
    assert_eq!(shown.kinds.last(), Some(&json!("tooltip")));
    assert_eq!(shown.open, nothing());
    assert!(!hidden.has_tooltip());
    assert_eq!(label.gaps, gaps(None, Some(42)));
    assert!(!empty.has_tooltip());
}

#[test]
fn a_control_shows_the_tooltip_of_the_button_that_the_application_names() {
    let chip = |more| {
        let own = json!({"label":"Tag","onDeleted":true});
        widget("material.InputChip", with(own, more))
    };
    let [shown, empty, unnamed, unknown] = drawn([
        chip(json!({"visibleTooltip":"deleteButton"})),
        chip(json!({"visibleTooltip":"deleteButton","deleteButtonTooltipMessage":""})),
        chip(json!({"deleteButtonTooltipMessage":"Remove"})),
        chip(json!({"visibleTooltip":"nextMonth"})),
    ]);
    assert_eq!(shown.gaps, gaps(Some(24), None));
    assert_eq!(shown.open, nothing());
    assert!(!empty.has_tooltip());
    assert!(!unnamed.has_tooltip());
    // A chip has no button for the next month.
    assert_eq!(unknown.open.len(), 1);
}
