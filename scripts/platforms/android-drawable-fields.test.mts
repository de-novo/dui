// SDK 37.2 res/values/attrs.xml, GradientDrawable and InsetDrawable.
// https://developer.android.com/guide/topics/resources/drawable-resource
import assert from "node:assert/strict";
import test from "node:test";
import { androidLayout } from "./android.mjs";
import { convertElements } from "./convert.mjs";

const file = "res/drawable/paint.xml";
const ns = 'xmlns:a="http://schemas.android.com/apk/res/android"';
const dp = (value: number) => ({ value, unit: "dp" });
const blue = [32, 64, 128, 255];
const ochre = [255, 232, 208, 255];
const from = {
  syntax: "inline",
  text: "shape",
  location: { file, line: 1, column: 1, start: 0, end: 5 },
};
function xml(body: string) {
  const source = body.replace("NS", ns);
  const rows: ReturnType<typeof convertElements> = androidLayout(file, source, {
    resources: (raw: string) => (raw === "@color/ink" ? { value: blue } : undefined),
  });
  for (const row of rows)
    for (const { from } of row.style) {
      const { start, end } = from.location;
      assert.equal(from.location.file, file);
      assert.equal(Buffer.from(source).subarray(start, end).toString(), from.text);
    }
  return rows;
}
type Rows = ReturnType<typeof convertElements>;
function values(rows: Rows) {
  assert.deepEqual(
    rows.flatMap((r) => r.unresolvedStyle),
    [],
  );
  return Object.fromEntries(rows[0].style.map((s) => [s.property, s.value]));
}
function background(value: object) {
  return values(
    convertElements([[{ platform: "Android", path: "R.attr.background", value, from }]]),
  );
}
function rejected(rows: Rows) {
  assert.ok(rows.flatMap((r) => r.unresolvedStyle).length);
  assert.deepEqual(
    rows.flatMap((r) => r.style),
    [],
  );
}

test("a stroke changes the shape's corner geometry without replacing its solid color", () => {
  const corners = '<corners a:radius="6dp" a:topLeftRadius="9dp"/>';
  const stroke = '<stroke a:width="2dp" a:color="#204080"/>';
  const solid = '<solid a:color="#ffe8d0"/>';
  const source = `<shape NS a:shape="rectangle"><!-- π -->${corners}${solid}${stroke}</shape>`;
  const rows = xml(source);
  const paint = values(rows);
  assert.deepEqual(
    paint,
    background({
      drawable: "shape",
      shape: "rectangle",
      corners: { radius: dp(6), topLeftRadius: dp(9) },
      solid: ochre,
      stroke: { width: dp(2), color: blue },
    }),
  );
  assert.equal(paint.borderTopLeftRadius.value, 10);
  assert.equal(paint.borderBottomRightRadius.value, 7);
  assert.equal(paint.background.value, "#ffe8d0ff");
  assert.match(rows[0].style[0].from.text, /a:shape="rectangle".*a:color="#204080"/);
  assert.equal(values(xml(source.replace(stroke, ""))).borderTopLeftRadius.value, 9);
  assert.equal(values(xml(source.replace("9dp", "11dp"))).borderTopLeftRadius.value, 12);
  assert.deepEqual(
    values(xml(source.replace(corners + solid + stroke, stroke + solid + corners))),
    paint,
  );
  const bad = xml(source.replace("2dp", "@dimen/missing"));
  rejected(bad);
  assert.ok(
    bad[0].unresolvedStyle.some(
      (entry) => "text" in entry && String(entry.text).includes("@dimen/missing"),
    ),
  );
  rejected(xml(source.replace("2dp", "2px")));
  rejected(xml(source.replace(corners, corners + corners)));
  rejected(xml(source.replace("#ffe8d0", "@color/missing")));
});

test("dash gap omission leaves zero and dash width omission selects the solid stroke", () => {
  const source =
    '<shape NS><stroke a:color="#204080" a:width="2dp" a:dashGap="3dp" a:dashWidth="7dp"/></shape>';
  const stroke = values(xml(source));
  assert.equal(stroke.borderDashGap.value, 3);
  assert.equal(stroke.borderDashLength.value, 7);
  assert.equal(values(xml(source.replace("3dp", "8dp"))).borderDashGap.value, 8);
  assert.equal(values(xml(source.replace(' a:dashGap="3dp"', ""))).borderDashGap.value, 0);
  const solid = values(xml(source.replace(' a:dashWidth="7dp"', "")));
  assert.equal(solid.borderDashLength, undefined);
  assert.ok(solid.boxShadow);
});

test("ring dimensions are distinct from the level of a gradient", () => {
  const source =
    '<shape NS a:shape="ring" a:useLevel="false" a:innerRadius="20dp" a:thickness="4dp"><solid a:color="@color/ink"/></shape>';
  const paint = values(xml(source));
  assert.deepEqual(
    paint,
    background({
      drawable: "shape",
      shape: "ring",
      innerRadius: dp(20),
      thickness: dp(4),
      useLevel: false,
      solid: blue,
    }),
  );
  assert.notDeepEqual(values(xml(source.replace("20dp", "14dp"))).boxShape, paint.boxShape);
  assert.equal(values(xml(source.replace(' a:useLevel="false"', ""))).boxShape, undefined);
  rejected(xml(source.replace('a:innerRadius="20dp"', 'a:innerRadiusRatio="6"')));
  rejected(xml(source.replace("false", "invalid")));
  rejected(xml(source.replace("ring", "rectangle")));
  const oval = values(xml('<shape NS a:shape="oval"/>'));
  assert.deepEqual(oval.borderTopRightRadius, { kind: "length", unit: "percent", value: 50 });
});

test("resolved and inline inset children retain their geometry and explicit overrides", () => {
  const source = '<inset NS a:inset="4dp" a:drawable="@color/ink" a:insetLeft="9dp"/>';
  const shape = (s: string) => values(xml(s)).boxShape.clips[0].shape.inset;
  assert.deepEqual(shape(source).left, dp(9));
  assert.deepEqual(shape(source.replace("9dp", "0dp")).left, dp(4));
  assert.deepEqual(shape(source.replace("9dp", "0%")).left, { value: 0, unit: "px" });
  assert.deepEqual(shape(source.replace("9dp", "10%")).left, { value: 10, unit: "percent" });
  rejected(xml(source.replace("9dp", "100%")));
  rejected(xml(source.replace("@color/ink", "@drawable/missing")));
  const inner = '<shape><corners a:radius="5dp"/><solid a:color="@color/ink"/></shape>';
  const inline = values(xml(`<inset NS a:insetTop="8dp">${inner}</inset>`));
  assert.deepEqual(
    inline,
    background({
      drawable: "inset",
      insetTop: dp(8),
      child: { drawable: "shape", corners: { radius: dp(5) }, solid: blue },
    }),
  );
  rejected(xml(`<inset NS a:drawable="@color/ink">${inner}</inset>`));
});

test("a drawable group cannot borrow declarations from another owner or source", () => {
  const radius = {
    platform: "Android",
    path: "R.attr.radius",
    value: 6,
    unit: "dp",
    owner: "corners",
    container: { tag: "shape" },
    from,
  };
  const other = { ...radius, path: "R.attr.topRightRadius", value: 10 };
  rejected(convertElements([[{ ...radius, owner: "View" }]]));
  rejected(convertElements([[{ ...radius, container: { tag: "selector" } }]]));
  rejected(convertElements([[radius, { ...other, from: { ...from, text: "other" } }]]));
  rejected(convertElements([[radius, { ...other, value: undefined }]]));
  const value = values(convertElements([[radius, other]]));
  assert.equal(value.borderTopRightRadius.value, 10);
  assert.equal(value.borderTopLeftRadius.value, 6);
});
