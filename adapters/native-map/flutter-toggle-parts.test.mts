// Flutter 3.50.4, packages/flutter/lib/src/widgets/toggleable.dart:561-569,618-650.
// Material checkbox.dart:613, radio.dart:782 and switch.dart:1073 select the
// widget radius before the theme radius. The painter uses it as a radius.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElements } from "../../scripts/platforms/convert.mjs";
import { controlTree, type ControlNode as Node } from "./controls.mts";

const convertElement = (facts: Parameters<typeof convertElements>[0][number]) =>
  convertElements([facts])[0];
const location = { file: "widget.dart", line: 1, column: 1, start: 0, end: 1 };
const fact = (path: string, value: unknown, unit?: string) => ({
  platform: "Flutter",
  path,
  value,
  unit,
  from: { syntax: "inline", text: path, location },
});
type Fact = ReturnType<typeof fact>;
const radius = (owner: string, n: unknown, unit = "dp") => fact(owner + ".splashRadius", n, unit);
const make = (type: string, value: boolean, ...facts: Fact[]) =>
  controlTree(
    {
      platform: "flutter",
      type,
      location,
      facts,
      arguments: {
        value,
        onChanged: true,
        ...(type.includes("Radio") ? { groupValue: true } : {}),
        ...(type.endsWith("ListTile") ? { title: "Enabled" } : {}),
      },
    },
    convertElement,
  );

const layer = (node: Node) =>
  (node.control?.parts ?? [])
    .filter(({ part }) => part === "state-layer")
    .flatMap(({ style }) => style);
const size = (n: number, from: Fact["from"]) =>
  ["width", "height"].map((property) => ({
    property,
    value: { kind: "length", value: 2 * n, unit: "dp" },
    from,
  }));

for (const [name, kind, slot] of [
  ["Checkbox", "checkbox", "trailing"],
  ["Radio", "radio-button", "leading"],
  ["Switch", "switch", "trailing"],
]) {
  const widget = "material." + name;
  const theme = widget + "ThemeData";
  const tile = widget + "ListTile";
  const control = (node: Node) => {
    if (node.control?.kind === kind) return node;
    assert.equal(node.control?.kind, "list-row");
    const child = node.children?.find((c) => c.control?.kind === kind);
    assert.ok(child);
    assert.deepEqual(node.control?.slots?.[slot], [child.id]);
    assert.deepEqual(layer(node), []);
    return child;
  };

  test(name + " sends its reaction diameter only to the toggle, including in a list tile", () => {
    for (const checked of [false, true]) {
      for (const owner of [widget, theme, tile, "widgets.ToggleablePainter"]) {
        const type = owner === tile ? tile : widget;
        const absent = control(make(type, checked));
        assert.deepEqual(layer(absent), []);
        assert.equal(absent.unresolvedStyle, undefined);
        for (const n of [0, 0.25, 17]) {
          const input = radius(owner, n);
          const node = make(type, checked, input);
          const target = control(node);
          assert.equal(target.control?.state?.includes("checked") ?? false, checked);
          assert.deepEqual(layer(target), size(n, input.from), owner);
          assert.equal(target.unresolvedStyle, undefined);
          assert.equal(node.unresolvedStyle, undefined);
        }
        for (const invalid of [radius(owner, -1), radius(owner, 5, "px"), radius(owner, "5")]) {
          const node = make(type, checked, invalid);
          const target = control(node);
          assert.deepEqual(layer(target), []);
          assert.deepEqual(
            target.unresolvedStyle?.map((x) => x.text),
            [invalid.path],
          );
          if (type === tile) assert.equal(node.unresolvedStyle, undefined);
        }
      }
    }
  });

  test(name + " keeps the list tile reaction on the child in each interaction state", () => {
    for (const state of ["hovered", "focused", "pressed"]) {
      const input = { ...radius(tile, 14), state };
      const child = control(make(tile, true, input));
      assert.deepEqual(child.control?.parts, [
        { part: "state-layer", state: [state], style: size(14, input.from) },
      ]);
    }
  });

  test(name + " prefers its own splash radius to a theme in either order", () => {
    const a = radius(theme, 22);
    const b = radius(widget, 11);
    for (const pair of [
      [a, b],
      [b, a],
    ]) {
      const node = make(widget, true, ...pair);
      assert.deepEqual(layer(node).slice(-2), size(11, b.from));
      assert.equal(node.unresolvedStyle, undefined);
    }
    const tileRadius = radius(tile, 10);
    const title = fact("material.ListTileThemeData.textColor", [0, 0, 255, 255]);
    const row: Node = make(tile, true, tileRadius, title);
    assert.deepEqual(layer(control(row)), size(10, tileRadius.from));
    const color = row.control?.parts?.find((p) => p.part === "title")?.style[0];
    assert.deepEqual(color?.value, { kind: "color", value: "#0000ffff" });
    assert.deepEqual(color?.from, title.from);
  });
}

// Flutter 3.50.4, packages/flutter/lib/src/cupertino/switch.dart:687-693,1180-1217.
// The labels are separate marks, gated by the MediaQuery preference. Neither
// has a corresponding control part, so neither color belongs on the track.
test("Cupertino switch label colors keep distinct targets and explicit control gaps", () => {
  const type = "cupertino.CupertinoSwitch";
  const on = fact(type + ".onLabelColor", [255, 0, 0, 255]);
  const off = fact(type + ".offLabelColor", [0, 0, 255, 255]);
  for (const checked of [false, true]) {
    assert.equal(make(type, checked).unresolvedStyle, undefined);
    for (const [input, label, color] of [
      [on, "onLabel", "#ff0000ff"],
      [off, "offLabel", "#0000ffff"],
    ] as const) {
      const result = convertElement([input]);
      assert.deepEqual(result.style, []);
      assert.deepEqual(result.parts, [
        {
          on: label,
          style: [{ property: "color", value: { kind: "color", value: color }, from: input.from }],
          unresolvedStyle: [],
        },
      ]);
      const node: Node = make(type, checked, input);
      assert.equal(node.control?.state?.includes("checked") ?? false, checked);
      assert.equal(node.control?.parts, undefined);
      assert.deepEqual(
        node.unresolvedStyle?.map(({ reason, text }) => [reason, text]),
        [["The color of " + label + " of " + type + " has no place in the model", input.path]],
      );
    }
    const both: Node = make(type, checked, on, off);
    assert.deepEqual(both.unresolvedStyle?.map((x) => x.text).sort(), [on.path, off.path].sort());
  }
});
