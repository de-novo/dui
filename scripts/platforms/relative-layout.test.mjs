import assert from "node:assert/strict";
import test from "node:test";
import { androidLayout } from "./android.mjs";

const layout = (children, options) =>
  androidLayout(
    "res/layout/a.xml",
    `<RelativeLayout xmlns:android="http://schemas.android.com/apk/res/android" android:layout_width="match_parent" android:layout_height="match_parent">${children}</RelativeLayout>`,
    options,
  ).slice(1);
const view = (attributes, width = "wrap_content", height = "wrap_content") =>
  `<TextView android:layout_width="${width}" android:layout_height="${height}" ${attributes}/>`;
const constraint = ({ style }) => style.find(({ property }) => property === "edgeConstraint")?.value.value;

test("a view beside another keeps the margins of both", () => {
  const [icon, title, below] = layout(
    view(`android:id="@+id/icon" android:layout_margin="8dp"`, "40dp", "40dp") +
      view(
        `android:id="@+id/title" android:layout_toRightOf="@id/icon" android:layout_alignTop="@id/icon" android:layout_marginLeft="4dp"`,
        "match_parent",
      ) +
      view(`android:layout_below="@id/icon" android:layout_alignParentRight="true" android:layout_marginTop="2dp"`),
    { direction: "ltr" },
  );
  assert.equal(constraint(icon), '"left = parent.left + 8, top = parent.top + 8"');
  assert.equal(
    constraint(title),
    '"left = #icon.right + 12, top = #icon.top, right = parent.right, bottom <= parent.bottom"',
  );
  assert.equal(
    constraint(below),
    '"top = #icon.bottom + 10, right = parent.right, left >= parent.left, bottom <= parent.bottom"',
  );
  assert.deepEqual(title.unresolvedStyle, []);
});

test("start and end follow the direction of the parent and win over left and right", () => {
  const children =
    view(`android:id="@+id/a"`) +
    view(`android:layout_toEndOf="@id/a" android:layout_toLeftOf="@id/a" android:layout_marginStart="3dp"`);
  assert.match(constraint(layout(children, { direction: "rtl" })[1]), /^"right = #a\.left - 3, left >= parent\.left/);
  assert.match(constraint(layout(children)[1]), /^"start = #a\.end \+ 3, end <= parent\.end/);
  assert.match(constraint(layout(children, { direction: "rtl" })[0]), /^"right = parent\.right/);
});

test("a baseline rule replaces the other vertical rules", () => {
  const [, value] = layout(
    view(`android:id="@+id/a"`) +
      view(`android:layout_alignBaseline="@id/a" android:layout_alignParentBottom="true" android:layout_centerHorizontal="true"`),
  );
  assert.equal(constraint(value), '"center-x = parent.center-x, baseline = #a.baseline"');
});

test("a view that is missing or gone, or a margin that is not known, leaves the place open", () => {
  for (const other of ["", view(`android:id="@+id/a" android:visibility="gone"`), view(`android:id="@+id/a" android:layout_marginBottom="@dimen/x"`)]) {
    const value = layout(other + view(`android:layout_below="@id/a"`)).at(-1);
    assert.equal(constraint(value), undefined);
    assert.match(value.unresolvedStyle[0].reason, /other child/);
  }
});

test("a parent-only center uses the child's width span and has exactly one constraint", () => {
  const opening = '<RelativeLayout xmlns:android="http://schemas.android.com/apk/res/android" android:layout_width="match_parent" android:layout_height="match_parent">';
  const centered = view(`android:layout_centerInParent="true" android:id="@+id/a"`);
  const text = 'android:layout_width="wrap_content"';
  const start = opening.length + "<TextView ".length;
  const expected = {
    property: "edgeConstraint",
    value: { kind: "keyword", value: '"center-x = parent.center-x, center-y = parent.center-y"' },
    from: {
      syntax: "inline", text,
      location: { file: "res/layout/a.xml", line: 1, column: start + 1, start, end: start + text.length },
    },
  };
  for (const extra of ["", view('android:layout_below="@id/a" android:layout_centerInParent="true"')]) {
    const [center, sibling] = layout(centered + extra);
    assert.deepEqual(center.style.filter((d) => d.property === "edgeConstraint"), [expected]);
    assert.deepEqual(center.unresolvedStyle, []);
    if (extra) {
      assert.deepEqual(sibling.style.filter((d) => d.property === "edgeConstraint").map((d) => d.value.value),
        ['"top = #a.bottom, center-x = parent.center-x, bottom <= parent.bottom"']);
      assert.deepEqual(sibling.unresolvedStyle, []);
    }
  }
});
