//! Values that a view hands down to every view in it.
use super::*;

fn node(kind: &str, given: V, modifiers: &[V]) -> V {
    with(widget(kind, given), json!({"modifiers":modifiers}))
}
fn shown(widget: V) -> V {
    tree(root("ios", "app", widget), quiet())
}
fn text_of(words: &str) -> V {
    node("SwiftUICore.Text", json!({"_":words}), &[])
}
fn disabled(value: V) -> V {
    json!({"name":"disabled","arguments":{"_":value}})
}
fn environment(key: &str, value: V) -> V {
    json!({"name":"environment","arguments":{"_":format!("\\.{key}"),"value":value}})
}
fn traits(given: V) -> V {
    node("UIKit.UITraitCollection", given, &[])
}
/// The states of every control of a kind.
fn states(element: &V, kind: &str) -> V {
    nodes(element)
        .into_iter()
        .filter(|node| is_kind(node, kind))
        .map(|node| json!(items(node, "control.state")))
        .collect()
}

#[test]
fn a_disabled_view_disables_the_controls_in_it_however_deep_and_no_text() {
    let button = node("SwiftUI.Button", json!({"_":"Go"}), &[]);
    let inner = node("SwiftUI.HStack", json!({"content":[button]}), &[]);
    let off = [disabled(json!(true))];
    let [stack, list] = made([
        shown(node(
            "SwiftUI.VStack",
            json!({"content":[text_of("Mail"),inner]}),
            &off,
        )),
        shown(node("SwiftUI.List", json!({"content":[button]}), &off)),
    ]);
    assert_eq!(states(&stack, "button"), json!([["disabled"]]));
    assert_eq!(open(&stack), Vec::<&str>::new());
    assert_eq!(states(&list, "button"), json!([["disabled"]]));
    assert_eq!(states(&list, "list-row"), json!([[]]));
}

#[test]
fn disabled_false_undoes_nothing_and_only_the_environment_enables_a_control_again() {
    let button = |modifiers: &[V]| {
        let button = node("SwiftUI.Button", json!({"_":"Go"}), modifiers);
        shown(node(
            "SwiftUI.VStack",
            json!({"content":[button]}),
            &[disabled(json!(true))],
        ))
    };
    let enabled = environment("isEnabled", json!(true));
    let [still, again, both] = made([
        button(&[disabled(json!(false))]),
        button(std::slice::from_ref(&enabled)),
        button(&[enabled, disabled(json!(true))]),
    ]);
    assert_eq!(states(&still, "button"), json!([["disabled"]]));
    assert_eq!(states(&again, "button"), json!([[]]));
    assert_eq!(states(&both, "button"), json!([[]]));
}

#[test]
fn a_value_that_is_not_known_stays_open_where_it_is_said() {
    let stack = |modifier| {
        shown(node(
            "SwiftUI.VStack",
            json!({"content":[text_of("Mail")]}),
            &[modifier],
        ))
    };
    let unknown = traits(json!({"$json":r#"{"displayGamut":"P3","activeAppearance":"someday"}"#}));
    let [theme, busy, view] = made([
        stack(environment("myTheme", json!("blue"))),
        stack(disabled(json!("isBusy"))),
        shown(node(
            "UIKit.UIView",
            json!({"traitCollection":unknown}),
            &[],
        )),
    ]);
    assert_says(open(&theme)[0], "What environment does to SwiftUI.VStack");
    assert_says(open(&busy)[0], "What disabled does");
    let named: Vec<_> = open(&view)
        .into_iter()
        .map(|reason| {
            let (_, rest) = reason.split_once("What ").expect("a named value");
            rest.split_whitespace().next().expect("a name")
        })
        .collect();
    assert_eq!(
        named,
        [
            "traitCollection.displayGamut",
            "traitCollection.activeAppearance"
        ]
    );
}

#[test]
fn a_view_of_uikit_hands_its_traits_down_beside_its_own_states() {
    let inactive = traits(json!({"activeAppearance":".inactive"}));
    let state = node(
        "UIKit.UICellConfigurationState",
        json!({"isDisabled":true,"traitCollection":inactive}),
        &[],
    );
    let cell = node(
        "UIKit.UITableViewCell",
        json!({"text":"Sound","configurationState":state}),
        &[],
    );
    let [row] = made([shown(node(
        "UIKit.UITableView",
        json!({"subviews":[cell]}),
        &[],
    ))]);
    assert_eq!(states(&row, "list-row"), json!([["disabled", "inactive"]]));
    assert_eq!(open(&row), Vec::<&str>::new());
}

fn split(more: V, width: &str) -> V {
    let panes = json!({"sidebar":text_of("Folders"),"detail":text_of("Mail")});
    shown(node(
        "SwiftUI.NavigationSplitView",
        with(panes, more),
        &[environment("horizontalSizeClass", json!(width))],
    ))
}

#[test]
fn a_narrow_split_view_shows_one_column_and_stays_open_when_nobody_says_which() {
    let detail = json!({"preferredCompactColumn":"NavigationSplitViewColumn.detail"});
    let [narrow, wide, unsaid] = made([
        split(detail, ".compact"),
        split(json!({}), ".regular"),
        split(json!({}), ".compact"),
    ]);
    assert_eq!(words(&narrow), ["Mail"]);
    let mut both = words(&wide);
    both.sort_unstable();
    assert_eq!(both, ["Folders", "Mail"]);
    assert_says(open(&unsaid)[0], "horizontalSizeClass");
}

#[test]
fn at_compact_width_a_split_view_does_not_hide_its_sidebar_beside_the_one_column() {
    let given = json!({"preferredCompactColumn":"detail","columnVisibility":"detailOnly"});
    let [regular, compact] = made([split(given.clone(), ".regular"), split(given, ".compact")]);
    assert_eq!(
        maybe(&regular, "control.numbers.hiddenSidebar"),
        Some(&json!(1))
    );
    assert_eq!(maybe(&compact, "control.numbers.hiddenSidebar"), None);
}

#[test]
fn at_compact_height_a_bar_button_has_its_other_picture_in_any_order_of_the_arguments() {
    let symbol = |name: &str| node("UIKit.UIImage", json!({"systemName":name}), &[]);
    let normal = format!("\"image\":{}", symbol("star"));
    let short = format!("\"landscapeImagePhone\":{}", symbol("star.fill"));
    let bar = |given: &str, height: &str| {
        let button = node("UIKit.UIBarButtonItem", json!({"$json":given}), &[]);
        let around = traits(json!({"verticalSizeClass":height}));
        shown(node(
            "UIKit.UIView",
            json!({"subviews":[button],"traitCollection":around}),
            &[],
        ))
    };
    let symbols = |element: &V| -> Vec<V> {
        nodes(element)
            .into_iter()
            .filter_map(|node| maybe(node, "symbol"))
            .map(|symbol| maybe(symbol, "name").cloned().unwrap_or(json!("")))
            .collect()
    };
    for given in [
        format!("{{{normal},{short}}}"),
        format!("{{{short},{normal}}}"),
    ] {
        let [compact, regular, filled] = made([
            bar(&given, ".compact"),
            bar(&given, ".regular"),
            shown(symbol("star.fill")),
        ]);
        assert_ne!(symbols(&filled).len(), 0);
        assert_eq!(symbols(&compact), symbols(&filled));
        assert_eq!(symbols(&regular).len(), 1);
    }
}

#[test]
fn the_bars_of_a_stack_go_at_compact_height_only_when_it_says_so() {
    let stack = |hides: bool| {
        let label = node("UIKit.UILabel", json!({"text":"Hi"}), &[]);
        let page = node(
            "UIKit.UIViewController",
            json!({"title":"Mail","view":label}),
            &[],
        );
        let around = traits(json!({"verticalSizeClass":".compact"}));
        shown(node(
            "UIKit.UINavigationController",
            json!({"viewControllers":[page],"hidesBarsWhenVerticallyCompact":hides,"traitCollection":around}),
            &[],
        ))
    };
    let [hidden, kept] = made([stack(true), stack(false)]);
    assert_eq!(words(&hidden), ["Hi"]);
    assert!(words(&kept).contains(&"Mail"));
    assert_says(open(&kept)[0], "verticalSizeClass");
}
