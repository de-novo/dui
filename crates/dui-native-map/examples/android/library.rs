//! What a layout says about the views of Material Components beyond their class and style.
use super::*;

const LIBRARY: &str = "com.google.android.material.";
const NAMES: &str = "xmlns:android=\"http://schemas.android.com/apk/res/android\" \
                     xmlns:app=\"http://schemas.android.com/apk/res-auto\"";
const LOOK: &str = "android-material";
const OLDER: &str = "android-material2";

fn layout(xml: &str, options: V) -> Vec<V> {
    let xml = format!("<FrameLayout {NAMES}>{xml}</FrameLayout>");
    let rows = call("androidLayout", json!(["a.xml", xml, options]));
    list(&rows)[1..].to_vec()
}

fn controls_in(xml: &str, options: V) -> V {
    layout(xml, options)
        .iter()
        .map(|view| view["control"].clone())
        .collect()
}

fn controls(xml: &str) -> V {
    controls_in(xml, undef())
}

fn view(kind: &str, attributes: &str, inside: &str) -> String {
    format!("<{LIBRARY}{kind} {attributes}>{inside}</{LIBRARY}{kind}>")
}

#[test]
fn the_length_of_a_step_gives_the_stops_of_a_slider_between_its_ends() {
    let slider =
        |attributes: &str| controls(&view("slider.Slider", attributes, ""))[0]["numbers"].take();
    let ends = "android:valueFrom=\"0\" android:valueTo=\"100\"";
    let stepped = |step: &str| slider(&format!("{ends} android:stepSize=\"{step}\""));
    same!(stepped("20"), {"maximum": 100, "minimum": 0, "steps": 4});
    same!(slider("android:stepSize=\"0.1\""), {"steps": 9});
    same!(stepped("0"), {"maximum": 100, "minimum": 0});
    // The library rejects a step that does not lead to the end.
    same!(stepped("30"), {"maximum": 100, "minimum": 0});
}

#[test]
fn a_field_that_opens_a_menu_is_a_drop_down_list_with_the_text_chosen_in_it() {
    let style = "style=\"@style/Widget.Material3.TextInputLayout.OutlinedBox.ExposedDropdownMenu\"";
    let rows = layout(
        &view(
            "textfield.TextInputLayout",
            &format!("{style} android:hint=\"City\""),
            "<AutoCompleteTextView android:text=\"Rome\"/>",
        ),
        undef(),
    );
    same!(
        [&rows[0]["control"], &rows[0]["controlTexts"]],
        [
            {"kind": "drop-down-list", "look": LOOK, "variant": "outlined"},
            {"label": "City", "text": "Rome"}
        ]
    );
    assert!(rows[1]["control"].is_null());
    let menu = view(
        "textfield.TextInputLayout",
        "app:endIconMode=\"dropdown_menu\"",
        "",
    );
    same!(
        controls_in(&menu, json!({"theme": "Theme.MaterialComponents.Light"})),
        [{"kind": "drop-down-list", "look": OLDER, "variant": "filled"}]
    );
}

#[test]
fn the_buttons_in_a_toolbar_take_its_colors() {
    let button = view(
        "button.MaterialButton",
        "style=\"?attr/borderlessButtonStyle\"",
        "",
    );
    let bar = |attributes: &str, inside: &str| {
        controls(&view(
            "dockedtoolbar.DockedToolbarLayout",
            attributes,
            inside,
        ))[1]
            .take()
    };
    same!(bar("", &button), {"kind": "button", "look": LOOK, "variant": "toolbar"});
    same!(
        bar("style=\"@style/Widget.Material3.DockedToolbar.Vibrant\"", &button),
        {"kind": "button", "look": LOOK, "variant": "toolbar-vibrant"}
    );
    // A button without a style of its own takes that of the bar.
    let plain = bar("", &view("button.MaterialButton", "", ""));
    assert_eq!(plain["variant"], "toolbar");
}

#[test]
fn the_bar_below_a_page_and_the_styles_that_follow_the_mode_have_variants_of_their_own() {
    let bar = "bottomappbar.BottomAppBar";
    same!(
        controls(&view(bar, "", "")),
        [{"kind": "toolbar", "look": LOOK, "variant": "bottom"}]
    );
    let legacy = "style=\"@style/Widget.Material3.BottomAppBar.Legacy\"";
    assert_eq!(
        controls(&view(bar, legacy, ""))[0]["variant"],
        "bottom-legacy"
    );
    let primary = "primary-surface";
    for (kind, style, control, variant) in [
        (
            bar,
            "BottomAppBar.PrimarySurface",
            "toolbar",
            "bottom-primary-surface",
        ),
        (
            "appbar.MaterialToolbar",
            "Toolbar.PrimarySurface",
            "navigation-bar",
            primary,
        ),
        (
            "appbar.MaterialToolbar",
            "Toolbar.Surface",
            "navigation-bar",
            "surface",
        ),
        (
            "bottomnavigation.BottomNavigationView",
            "BottomNavigationView.PrimarySurface",
            "tab-bar",
            primary,
        ),
        (
            "navigationrail.NavigationRailView",
            "NavigationRailView.PrimarySurface",
            "navigation-rail",
            primary,
        ),
        (
            "tabs.TabLayout",
            "TabLayout.PrimarySurface",
            "tab-strip",
            primary,
        ),
    ] {
        let style = format!("style=\"@style/Widget.MaterialComponents.{style}\"");
        same!(
            controls(&view(kind, &style, ""))[0],
            {"kind": control, "look": OLDER, "variant": variant}
        );
    }
}

#[test]
fn a_progress_indicator_can_have_the_shape_of_a_wave() {
    let style = "style=\"@style/Widget.Material3Expressive.LinearProgressIndicator.Wavy\"";
    same!(
        controls(&view(
            "progressindicator.LinearProgressIndicator",
            &format!("{style} android:progress=\"40\""),
            ""
        )),
        [{"kind": "progress-bar", "look": LOOK, "variant": "wavy", "numbers": {"maximum": 100, "value": 40}}]
    );
}

#[test]
fn a_drawer_and_the_page_of_a_search_start_closed() {
    let over = "androidx.drawerlayout.widget.DrawerLayout";
    let drawer = view(
        "navigation.NavigationView",
        "android:layout_gravity=\"start\"",
        "",
    );
    let rows = layout(
        &format!("<{over}><LinearLayout/>{drawer}</{over}>"),
        undef(),
    );
    assert!(first(&rows[1], "display").is_null());
    let closed = first(&rows[2], "display");
    assert_eq!(closed["value"]["value"], "none");
    assert_eq!(
        closed["from"]["text"],
        format!("<{LIBRARY}navigation.NavigationView")
    );
    // Beside a page a drawer has nowhere to go.
    assert!(first(&layout(&drawer, undef())[0], "display").is_null());
    let search = layout(&view("search.SearchView", "", ""), undef());
    assert_eq!(first(&search[0], "display")["value"]["value"], "none");
}

#[test]
fn a_view_with_an_anchor_stands_at_a_point_of_it_and_a_floating_button_in_the_bar_below_a_page() {
    const PAGE: &str = "androidx.coordinatorlayout.widget.CoordinatorLayout";
    let page = |inside: &str, options: V| {
        let xml = format!("<{PAGE} {NAMES}>{inside}</{PAGE}>");
        call("androidLayout", json!(["a.xml", xml, options]))
    };
    let fab = |attributes: &str| view("floatingactionbutton.FloatingActionButton", attributes, "");
    let wrap = "android:layout_width=\"wrap_content\" android:layout_height=\"wrap_content\"";
    let ltr = json!({"direction": "ltr"});
    let bar = view(
        "bottomappbar.BottomAppBar",
        "android:id=\"@+id/bar\" app:fabAlignmentMode=\"end\"",
        "",
    );
    let inside = bar + &fab(&format!("{wrap} app:layout_anchor=\"@id/bar\""));
    let rows = page(&inside, ltr.clone());
    assert_eq!(rows[0].get("parent"), Some(&V::Null));
    same!(
        rows[1]["control"],
        {"kind": "toolbar", "look": LOOK, "variant": "bottom", "numbers": {"button-end": 1}}
    );
    same!(
        [
            &rows[2]["parent"],
            &rows[2]["slot"],
            &rows[2]["control"]["kind"]
        ],
        [1, "floating-button", "floating-action-button"]
    );

    let constraint = |view: &V| first(view, "edgeConstraint")["value"]["value"].clone();
    let image = "<ImageView android:id=\"@+id/top\" android:layout_width=\"match_parent\" \
                 android:layout_height=\"200dp\"/>";
    let placed = |attributes: &str, options: V| {
        let own = format!(
            "{wrap} android:layout_margin=\"16dp\" app:layout_anchor=\"@id/top\" {attributes}"
        );
        let rows = page(&format!("{image}{}", fab(&own)), options);
        list(&rows)[1..].iter().map(constraint).collect::<V>()
    };
    let x = "left >= parent.left + 16, right <= parent.right - 16";
    let y = "top >= parent.top + 16, bottom <= parent.bottom - 16";
    let end = "app:layout_anchorGravity=\"bottom|end\"";
    same!(
        placed(end, ltr.clone()),
        [
            "\"left = parent.left, right = parent.right, top = parent.top\"",
            format!("\"center-x = #top.right @500, {x}, center-y = #top.bottom @500, {y}\"")
        ]
    );
    let rtl = placed(end, json!({"direction": "rtl"}));
    assert!(word(&rtl[1]).starts_with("\"center-x = #top.left @500"));
    // A gravity that names one axis leaves the view before the point along the other.
    same!(
        placed(&format!("{end} android:layout_gravity=\"right\""), ltr)[1],
        format!("\"left = #top.right @500, {x}, bottom = #top.bottom @500, {y}\"")
    );
    // The end is not a side while the direction is not known.
    let own = format!("{wrap} app:layout_anchor=\"@id/top\" {end}");
    let rows = page(&format!("{image}{}", fab(&own)), json!({}));
    assert!(constraint(&rows[2]).is_null());
    assert_eq!(list(&rows[2]["unresolvedStyle"]).len(), 1);
}
