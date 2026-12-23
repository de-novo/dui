// What a layout says about the views of Material Components beyond their class and style.
import assert from "node:assert/strict";
import test from "node:test";
import { androidLayout } from "./android.mjs";

const LIBRARY = "com.google.android.material.";
const NAMES =
  'xmlns:android="http://schemas.android.com/apk/res/android" xmlns:app="http://schemas.android.com/apk/res-auto"';
const layout = (xml, options) =>
  androidLayout("a.xml", `<FrameLayout ${NAMES}>${xml}</FrameLayout>`, options).slice(1);
const controls = (xml, options) => layout(xml, options).map(({ control }) => control);
const view = (type, attributes = "", inside = "") =>
  `<${LIBRARY}${type} ${attributes}>${inside}</${LIBRARY}${type}>`;
const look = "android-material";
const older = "android-material2";

test("the length of a step gives the stops of a slider between its ends", () => {
  const slider = (attributes) => controls(view("slider.Slider", attributes))[0].numbers;
  const ends = 'android:valueFrom="0" android:valueTo="100"';
  assert.deepEqual(slider(`${ends} android:stepSize="20"`), { maximum: 100, minimum: 0, steps: 4 });
  assert.deepEqual(slider('android:stepSize="0.1"'), { steps: 9 });
  assert.deepEqual(slider(`${ends} android:stepSize="0"`), { maximum: 100, minimum: 0 });
  // The library rejects a step that does not lead to the end.
  assert.deepEqual(slider(`${ends} android:stepSize="30"`), { maximum: 100, minimum: 0 });
});

test("a field that opens a menu is a drop-down list with the text chosen in it", () => {
  const style = 'style="@style/Widget.Material3.TextInputLayout.OutlinedBox.ExposedDropdownMenu"';
  const chosen = '<AutoCompleteTextView android:text="Rome"/>';
  const [field, text] = layout(
    view("textfield.TextInputLayout", `${style} android:hint="City"`, chosen),
  );
  assert.deepEqual(
    [field.control, field.controlTexts],
    [
      { kind: "drop-down-list", look, variant: "outlined" },
      { label: "City", text: "Rome" },
    ],
  );
  assert.equal(text.control, undefined);
  const theme = "Theme.MaterialComponents.Light";
  assert.deepEqual(
    controls(view("textfield.TextInputLayout", 'app:endIconMode="dropdown_menu"'), { theme }),
    [{ kind: "drop-down-list", look: older, variant: "filled" }],
  );
});

test("the buttons in a toolbar take its colors", () => {
  const text = view("button.MaterialButton", 'style="?attr/borderlessButtonStyle"');
  const bar = (attributes) => controls(view("dockedtoolbar.DockedToolbarLayout", attributes, text))[1];
  assert.deepEqual(bar(), { kind: "button", look, variant: "toolbar" });
  assert.deepEqual(bar('style="@style/Widget.Material3.DockedToolbar.Vibrant"'), {
    kind: "button",
    look,
    variant: "toolbar-vibrant",
  });
  // A button without a style of its own takes that of the bar.
  const plain = view("dockedtoolbar.DockedToolbarLayout", "", view("button.MaterialButton"));
  assert.equal(controls(plain)[1].variant, "toolbar");
});

test("the bar below a page and the styles that follow the mode have variants of their own", () => {
  assert.deepEqual(controls(view("bottomappbar.BottomAppBar")), [
    { kind: "toolbar", look, variant: "bottom" },
  ]);
  const legacy = 'style="@style/Widget.Material3.BottomAppBar.Legacy"';
  assert.equal(controls(view("bottomappbar.BottomAppBar", legacy))[0].variant, "bottom-legacy");
  const styled = (type, style) =>
    controls(view(type, `style="@style/Widget.MaterialComponents.${style}"`))[0];
  for (const [type, style, kind, variant = "primary-surface"] of [
    ["bottomappbar.BottomAppBar", "BottomAppBar.PrimarySurface", "toolbar", "bottom-primary-surface"],
    ["appbar.MaterialToolbar", "Toolbar.PrimarySurface", "navigation-bar"],
    ["appbar.MaterialToolbar", "Toolbar.Surface", "navigation-bar", "surface"],
    ["bottomnavigation.BottomNavigationView", "BottomNavigationView.PrimarySurface", "tab-bar"],
    ["navigationrail.NavigationRailView", "NavigationRailView.PrimarySurface", "navigation-rail"],
    ["tabs.TabLayout", "TabLayout.PrimarySurface", "tab-strip"],
  ])
    assert.deepEqual(styled(type, style), { kind, look: older, variant });
});

test("a progress indicator can have the shape of a wave", () => {
  const style = 'style="@style/Widget.Material3Expressive.LinearProgressIndicator.Wavy"';
  assert.deepEqual(
    controls(view("progressindicator.LinearProgressIndicator", `${style} android:progress="40"`)),
    [{ kind: "progress-bar", look, variant: "wavy", numbers: { maximum: 100, value: 40 } }],
  );
});

test("a drawer and the page of a search start closed", () => {
  const over = "androidx.drawerlayout.widget.DrawerLayout";
  const drawer = view("navigation.NavigationView", 'android:layout_gravity="start"');
  const display = ({ style }) => style.find(({ property }) => property === "display");
  const [, page, closed] = layout(`<${over}><LinearLayout/>${drawer}</${over}>`);
  assert.equal(display(page), undefined);
  assert.equal(display(closed).value.value, "none");
  assert.equal(display(closed).from.text, `<${LIBRARY}navigation.NavigationView`);
  // Beside a page a drawer has nowhere to go.
  assert.equal(display(layout(drawer)[0]), undefined);
  assert.equal(display(layout(view("search.SearchView"))[0]).value.value, "none");
});

test("a view with an anchor stands at a point of it, and a floating button in the bar below a page", () => {
  const PAGE = "androidx.coordinatorlayout.widget.CoordinatorLayout";
  const page = (inside, options = { direction: "ltr" }) =>
    androidLayout("a.xml", `<${PAGE} ${NAMES}>${inside}</${PAGE}>`, options);
  const fab = (attributes) => view("floatingactionbutton.FloatingActionButton", attributes);
  const wrap = 'android:layout_width="wrap_content" android:layout_height="wrap_content"';
  const bar = (attributes) => view("bottomappbar.BottomAppBar", `android:id="@+id/bar" ${attributes}`);
  const [root, below, button] = page(bar('app:fabAlignmentMode="end"') + fab(`${wrap} app:layout_anchor="@id/bar"`));
  assert.equal(root.parent, null);
  assert.deepEqual(below.control, { kind: "toolbar", look, variant: "bottom", numbers: { "button-end": 1 } });
  assert.deepEqual([button.parent, button.slot, button.control.kind], [1, "floating-button", "floating-action-button"]);

  const constraint = ({ style }) => style.find(({ property }) => property === "edgeConstraint")?.value.value;
  const image = '<ImageView android:id="@+id/top" android:layout_width="match_parent" android:layout_height="200dp"/>';
  const placed = (attributes, options) =>
    page(image + fab(`${wrap} android:layout_margin="16dp" app:layout_anchor="@id/top" ${attributes}`), options)
      .slice(1)
      .map(constraint);
  const kept = {
    x: "left >= parent.left + 16, right <= parent.right - 16",
    y: "top >= parent.top + 16, bottom <= parent.bottom - 16",
  };
  const end = 'app:layout_anchorGravity="bottom|end"';
  assert.deepEqual(placed(end), [
    '"left = parent.left, right = parent.right, top = parent.top"',
    `"center-x = #top.right @500, ${kept.x}, center-y = #top.bottom @500, ${kept.y}"`,
  ]);
  assert.match(placed(end, { direction: "rtl" })[1], /^"center-x = #top\.left @500/);
  // A gravity that names one axis leaves the view before the point along the other.
  assert.equal(
    placed(`${end} android:layout_gravity="right"`)[1],
    `"left = #top.right @500, ${kept.x}, bottom = #top.bottom @500, ${kept.y}"`,
  );
  // The end is not a side while the direction is not known.
  const [, , unknown] = page(image + fab(`${wrap} app:layout_anchor="@id/top" ${end}`), {});
  assert.deepEqual([constraint(unknown), unknown.unresolvedStyle.length], [undefined, 1]);
});
