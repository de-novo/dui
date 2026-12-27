// Exercise the real interchange through Wasm, including the original
// widget facts and surrounding measurements in the proof fixtures.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertCase } from "../../scripts/platforms/surroundings-proofs.mjs";
import { convertElements } from "../../scripts/platforms/convert.mjs";

type Case = Parameters<typeof convertCase>[0];
type Fact = [string, unknown, { on?: string; owner?: string; unit?: string; state?: string }?];
function run(platform: string, facts: Fact[], around: Fact[] = []) {
  return convertCase({ platform, facts, around });
}
const gtk = (facts: Fact[], around: Fact[] = []) => run("GTK", facts, around);
function value(rows: ReturnType<typeof run>, property: string, on?: string) {
  const target = rows.find((row) => row.on === on);
  assert.ok(target, property);
  assert.equal(target.open, undefined);
  return Object.fromEntries(target.style)[property];
}
function gap(rows: ReturnType<typeof run>) {
  assert.ok(rows.some((row) => row.open?.length));
}
const dp = (value: number) => ({ kind: "length", value, unit: "dp" });

for (const name of ["gtk", "qt"])
  test(name + " surrounding fixtures retain their exact placements", () => {
    const data: { platform: string; cases: (Case & { gives: unknown })[] } = JSON.parse(
      readFileSync(
        new URL("../../fixtures/native-surroundings/" + name + ".json", import.meta.url),
        "utf8",
      ),
    );
    assert.ok(data.cases.length);
    for (const { facts, around, gives } of data.cases)
      assert.deepEqual(convertCase({ platform: data.platform, facts, around }), gives, facts[0][0]);
  });

test("GTK font limits and desktop resolution respect resets and missing measurements", () => {
  const metrics: Fact[] = [["Pango.FontMetrics.approximate-char-width", 7.5]];
  assert.deepEqual(value(gtk([["Label.width-chars", 4]], metrics), "minWidth"), dp(30));
  assert.deepEqual(value(gtk([["Label.width-chars", 0]], metrics), "minWidth"), dp(0));
  assert.deepEqual(gtk([["Label.width-chars", -1]], metrics), []);
  assert.deepEqual(gtk([], metrics), []);
  gap(gtk([["Label.width-chars", 4]]));
  gap(gtk([["Label.width-chars", 4]], [[metrics[0][0], "7.5"]]));
  const points: Fact = ["TextTag.size-points", 12];
  const font = (dpi: number) => value(gtk([["Settings.gtk-xft-dpi", dpi], points]), "fontSize");
  assert.deepEqual(font(192 * 1024), { kind: "length", value: 32, unit: "px" });
  assert.deepEqual(font(-1), value(gtk([points]), "fontSize"));
  assert.deepEqual(gtk([["TreeExpander.indent-for-depth", false]])[0].style, [
    ["paddingStart", dp(0)],
  ]);
  gap(gtk([["TreeExpander.indent-for-depth", true]]));
});

test("GTK layout arguments stay on their receiver and icon selection follows the selected dictionary", () => {
  const layout = { api: "Gtk.BoxLayout", args: { spacing: 9, orientation: 1 } };
  const box = (owner: string, api = layout.api) =>
    gtk([["Widget.layout-manager", { ...layout, api }, { owner }]]);
  assert.deepEqual(value(box("Gtk.Box"), "gap"), dp(9));
  gap(box("Other.Box"));
  gap(box("Gtk.Box", "Other.BoxLayout"));
  gap(box("Gtk.Box", "Gtk.CellAreaBox"));
  const files: Fact[] = [
    ["IconTheme.files", { A: { mail: "a.svg" }, B: { "mail-symbolic": "b-symbolic.svg" } }],
  ];
  const icon = (theme: string) =>
    gtk(
      [
        ["Settings.gtk-icon-theme-name", theme],
        ["Gtk.-gtk-icon-style", "symbolic"],
        ["Image.icon-name", "mail"],
      ],
      files,
    );
  assert.equal(value(icon("A"), "fillLayers", "icon").kind, "fillLayers");
  assert.equal(value(icon("B"), "background", "icon").value, "currentcolor");
  gap(icon("C"));
  assert.deepEqual(gtk([["Gtk.-gtk-icon-source", "builtin"]]), []);
  assert.equal(value(gtk([["Gtk.-gtk-icon-source", "none"]]), "display", "icon").value, "none");
});

test("Qt layer coordinates use the measured size and preserve input placement", () => {
  const rect = { x: -3, y: 7, width: 30, height: 20 };
  const source = (width: number, owner = "QtQuick.Item") =>
    run(
      "Qt",
      [["Item.layer.sourceRect", { ...rect, width }, { owner, on: "surface" }]],
      [["Item.size", { width: 90, height: 50 }]],
    );
  const transform = (x: number) => ({
    kind: "transforms",
    operations: [
      { translate: { x: { value: 3, unit: "dp" }, y: { value: -7, unit: "dp" } } },
      { scale: { x, y: 2.5 } },
    ],
  });
  assert.deepEqual(value(source(30), "transform", "surface"), transform(3));
  assert.deepEqual(value(source(45), "transform", "surface"), transform(2));
  gap(source(30, "Other.Item"));
  gap(source(0));
  gap(run("Qt", [["Item.layer.sourceRect", rect]]));
  assert.deepEqual(run("Qt", [], [["Item.size", { width: 90, height: 50 }]]), []);
  const anchors = run("Qt", [
    ["Item.anchors", { right: "parent.right", top: "icon.bottom", topMargin: 0 }],
    ["Item.anchors.margins", 6],
  ]);
  assert.equal(
    value(anchors, "edgeConstraint").value,
    '"right = parent.right - 6, top = #icon.bottom"',
  );
  gap(run("Qt", [["Item.anchors.left", "parent.left", { owner: "Other.Item" }]]));
});

const media = "Microsoft.UI.Xaml.Media.";
const win = (path: string, input: unknown, owner = "UIElement") =>
  run("WinUI", [["UIElement." + path, input, { owner }]]);
test("WinUI transforms keep order, pivots, zero scale, namespace and an explicit reset", () => {
  const scale = { type: media + "ScaleTransform", ScaleX: 0, ScaleY: 2, CenterX: 3 };
  const group = {
    type: media + "TransformGroup",
    Children: [scale, { type: media + "TranslateTransform", Y: 7 }],
  };
  const move = (x: number, y: number) => ({
    translate: { x: { value: x, unit: "dp" }, y: { value: y, unit: "dp" } },
  });
  assert.deepEqual(
    value(win("RenderTransformProperty", group, "Microsoft.UI.Xaml.Controls.Grid"), "transform"),
    {
      kind: "transforms",
      operations: [move(-3, 0), { scale: { x: 0, y: 2 } }, move(3, 0), move(0, 7)],
    },
  );
  const vertical = { type: media + "RotateTransform", Angle: 45, CenterY: -2 };
  assert.deepEqual(value(win("RenderTransform", vertical), "transform"), {
    kind: "transforms",
    operations: [move(0, 2), { rotate: { degrees: 45 } }, move(0, -2)],
  });
  const reset = win("RenderTransform", null);
  assert.deepEqual(reset, win("RenderTransform", []));
  assert.notDeepEqual(reset, run("WinUI", []));
  gap(win("RenderTransform", group, "Other.Grid"));
  gap(win("RenderTransform", { ...scale, ScaleX: null }));
  gap(win("RenderTransform", { ...scale, type: "Other.ScaleTransform" }));
  gap(win("RenderTransform", { type: media + "TranslateTransform", ScaleX: 3 }));
  const type = media + "Media3D.PerspectiveTransform3D";
  for (const Depth of [320, 640])
    assert.deepEqual(
      value(win("Transform3DProperty", { type, Depth, OffsetX: 0 }), "perspectiveDistance"),
      dp(Depth),
    );
  for (const item of [
    { type },
    { type, Depth: 0 },
    { type, Depth: 320, OffsetY: 1 },
    { type, Depth: { value: 20, unit: "pt" } },
  ])
    gap(win("Transform3D", item));
});

test("a desktop fixture reset leaves only the final WinUI transform with its original source", () => {
  type Recorded = { facts: { input: string; value: unknown }[]; style: unknown[] };
  const data: { cases: Recorded[] } = JSON.parse(
    readFileSync(new URL("../../fixtures/native-styles/desktop.json", import.meta.url), "utf8"),
  );
  const sample = data.cases.find((c) =>
    c.facts.some((f) => f.input === "WinUI/UIElement.Visibility"),
  );
  assert.ok(sample);
  const facts = sample.facts.map(({ input, value }, index) => {
    const [platform, path] = input.split("/");
    return {
      platform,
      path,
      value,
      from: {
        syntax: "inline",
        text: input,
        location: { file: "view.xaml", line: index + 1, column: 1, start: index, end: index + 1 },
      },
    };
  });
  const [row] = convertElements([facts]);
  assert.deepEqual(row.unresolvedStyle, []);
  assert.deepEqual(
    row.style.map(({ property, value }) => ({ property, value })),
    sample.style,
  );
  for (const item of row.style) assert.deepEqual(item.from, facts.at(-1)?.from);
});
