// Flutter 3.50.4. Compare bundles to the direct inputs recorded by
// scripts/platforms/flutter-host/test/dressed.dart for the same control.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertElements } from "../../scripts/platforms/convert.mjs";
import { controlTree, type ControlNode } from "./controls.mjs";
import { withFlutterStyles } from "./flutter.mts";

type Fact = Parameters<typeof convertElements>[0][number][number];
const location = { file: "control.dart", line: 1, column: 1, start: 0, end: 7 };
const fact = (name: string, value: unknown, state?: string): Fact => ({
  platform: "Flutter",
  path: "material." + name,
  value,
  from: { syntax: "inline", text: name, location },
  ...(state && { state }),
});
const build = (type: string, args: object, ...facts: Fact[]) =>
  controlTree(
    { platform: "flutter", type, location, arguments: args, facts },
    (row) => convertElements([row])[0],
  );
const button = (type: string, ...facts: Fact[]) =>
  build("material." + type, { child: "Go", onPressed: true }, ...facts);
const part = (node: ControlNode, slot: string) =>
  (node.control?.parts ?? []).filter((p) => p.part === slot).flatMap((p) => p.style);
const label = (node: ControlNode) => part(node, "label");
const font = (size: number) => ({ fontSize: { value: size, unit: "dp" } });
const style = (n: number) => ({ textStyle: { value: font(n) } });
const wrapped = (n: number) => ({ style: { value: style(n) } });
const direct = (outer: Fact, path: string, value: unknown) => ({
  ...outer,
  path: "material." + path,
  value,
});

for (const name of ["FilledButton", "TextButton", "ElevatedButton", "OutlinedButton"]) {
  test(name + " selects the shared label style from its own component theme", () => {
    const app = "ThemeData." + name[0].toLowerCase() + name.slice(1) + "Theme";
    const theme = fact(app, wrapped(20));
    for (const n of [20, 23]) {
      for (const source of [
        fact(app, wrapped(n)),
        fact(name + "Theme.data", wrapped(n)),
        fact(name + "ThemeData.style", style(n)),
        fact("ButtonStyleButton.style", style(n)),
      ]) {
        const node = button(name, source);
        assert.deepEqual(node, button(name, direct(source, "ButtonStyle.textStyle", font(n))));
        const size = label(node).find((d) => d.property === "fontSize");
        assert.deepEqual(size?.value, { kind: "length", value: n, unit: "dp" });
        assert.deepEqual(size?.from, source.from);
        assert.equal(node.style, undefined);
      }
    }
    const own = fact("ButtonStyle.textStyle", { fontWeight: { value: 700 } });
    for (const inputs of [
      [own, theme],
      [theme, own],
    ]) {
      const node = button(name, ...inputs);
      assert.deepEqual(node, button(name, own));
      assert.ok(label(node).some((d) => d.property === "fontWeight" && d.value.value === 700));
    }
    assert.deepEqual(
      button(name, theme, fact("ButtonStyleButton.style", { textStyle: { value: null } })),
      button(name, theme),
    );
    assert.deepEqual(button(name, theme, fact(name + "Theme.data", {})), button(name));
    assert.deepEqual(label(button(name)), []);
  });
}

test("state-specific text keeps its state and a bad value or unrelated receiver never paints", () => {
  const hover = fact("ThemeData.textButtonTheme", wrapped(27), "hovered");
  const node = button("TextButton", hover);
  assert.deepEqual(node, button("TextButton", direct(hover, "ButtonStyle.textStyle", font(27))));
  assert.ok(node.control?.parts?.some((p) => p.part === "label" && p.state?.includes("hovered")));
  for (const bad of [
    fact("ThemeData.filledButtonTheme", wrapped(25)),
    fact("ButtonStyleButton.style", { textStyle: 42 }),
    fact("TextButtonThemeData.style", {
      textStyle: { value: { fontSize: { value: "bad", unit: "dp" } } },
    }),
    { ...hover, unit: "dp" },
  ]) {
    const wrong = button("TextButton", bad);
    assert.ok(!label(wrong).some((d) => d.property === "fontSize" && d.value.kind === "length"));
    assert.ok(wrong.unresolvedStyle?.some((x) => x.text === bad.from.text));
  }
  const missing = { platform: "flutter", facts: [hover] };
  assert.equal(withFlutterStyles(missing, "button"), missing);
  const wrong = { ...missing, type: "app.TextButton" };
  assert.equal(withFlutterStyles(wrong, "button"), wrong);
});

test("an invalid style holder is reported without displacing another state's label", () => {
  const focus = fact("ThemeData.textButtonTheme", wrapped(23), "focused");
  const expected = button("TextButton", focus);
  for (const state of ["hovered", "disabled", "hovered/focused"]) {
    const malformed = fact("ButtonStyleButton.style", { textStyle: 42 }, state);
    for (const inputs of [
      [focus, malformed],
      [malformed, focus],
    ]) {
      const shown = button("TextButton", ...inputs);
      assert.deepEqual(shown.control?.parts, expected.control?.parts);
      assert.deepEqual(shown.unresolvedStyle, [
        { ...malformed.from, reason: "Invalid Flutter control style member" },
      ]);
      assert.equal(malformed.state, state);
    }
  }
});

type Host = { type: string; arguments: object; facts: Pick<Fact, "path" | "value" | "unit">[] };
const host: Record<string, { tree: Host }> = JSON.parse(
  readFileSync(
    new URL("../../rules/controls/measured/flutter-styles.v1.json", import.meta.url),
    "utf8",
  ),
).cases;
const recorded = (variant: string) => {
  const { type, arguments: args, facts } = host["part." + variant + "-material3"].tree;
  const inputs = facts.map((f) => ({ ...fact(variant, f.value), ...f }));
  return { show: (...row: Fact[]) => build(type, args, ...row), inputs };
};

test("a WidgetStatePropertyAll reproduces the recorded button_text label", () => {
  const { show, inputs } = recorded("button_text");
  const all = {
    type: "widgets.WidgetStatePropertyAll",
    arguments: { value: { value: inputs[0].value } },
  };
  const bundle = direct(inputs[0], "ButtonStyleButton.style", { textStyle: { value: all } });
  const node = show(bundle);
  assert.deepEqual(node, show(...inputs));
  assert.ok(label(node).some((d) => d.property === "fontSize" && d.value.value === 20));
});

test("IconButton selects the style before its icon size argument and component theme", () => {
  const icon = { type: "widgets.Icon", arguments: { icon: "Icons.add" } };
  const show = (...row: Fact[]) => build("material.IconButton", { icon, onPressed: true }, ...row);
  const size = (n: number) => ({ value: n, unit: "dp" });
  const theme = fact("ThemeData.iconButtonTheme", { style: { value: { iconSize: size(16) } } });
  const own = { ...fact("IconButton.iconSize", 20), unit: "dp" };
  const explicit = fact("IconButton.style", { iconSize: size(25) });
  const widths = (...row: Fact[]) =>
    part(show(...row), "icon")
      .filter((d) => d.property === "width")
      .map((d) => d.value.value);
  assert.deepEqual(widths(explicit, theme, own), [25]);
  assert.deepEqual(widths(own, theme), [20]);
  assert.deepEqual(widths(theme), [16]);
  assert.deepEqual(widths(), []);
  const invalid = fact("IconButton.style", { iconSize: { value: 12, unit: "px" } });
  assert.ok(
    part(show(invalid), "icon").every(
      (d) => d.property !== "width" || d.value.kind === "unresolved",
    ),
  );
  assert.ok(show(invalid).unresolvedStyle?.some((x) => x.text === invalid.from.text));
});

test("chip_chosen retains its own checkmark and merges label fields with the theme", () => {
  const { show, inputs } = recorded("chip_chosen");
  const [check, text, own] = inputs;
  const data = { checkmarkColor: { value: check.value }, labelStyle: { value: text.value } };
  for (const path of ["ChipTheme.data", "ThemeData.chipTheme"]) {
    const theme = direct(check, path, data);
    const node = show(own, theme);
    assert.deepEqual(label(node), label(show(...inputs)));
    assert.deepEqual(part(node, "mark"), part(show(own), "mark"));
    assert.ok(part(node, "mark").some((d) => d.value.value === "#204080ff"));
    assert.ok(part(show(theme), "mark").some((d) => d.value.value === "#208040ff"));
    const merged = label(show(fact("FilterChip.labelStyle", font(19)), theme));
    assert.ok(merged.some((d) => d.value.value === "#c04020ff"));
    assert.ok(merged.some((d) => d.property === "fontSize" && d.value.value === 19));
  }
});

for (const variant of ["field_texts", "field_hint", "field_error", "field_label", "field_icons"]) {
  test(variant + " follows the recorded decoration and skips removed inputs", () => {
    const { show, inputs } = recorded(variant);
    const decoration = inputs.filter((f) => f.path.startsWith("material.InputDecoration."));
    const rest = inputs.filter((f) => !decoration.includes(f));
    assert.ok(decoration.length);
    const values = Object.fromEntries(
      decoration.map(({ path, value, unit }) => [path.split(".")[2], { value, unit }]),
    );
    const node = show(direct(decoration[0], "TextField.decoration", values), ...rest);
    assert.deepEqual(node, show(...inputs));
    assert.ok(node.control?.parts?.length);
    const theme = direct(decoration[0], "ThemeData.inputDecorationTheme", values);
    assert.deepEqual(
      show(theme, ...rest),
      show(
        ...decoration.map((f) => ({
          ...f,
          path: f.path.replace("InputDecoration.", "InputDecorationThemeData."),
        })),
        ...rest,
      ),
    );
    assert.deepEqual(show(theme, fact("TextField.decoration", null), ...rest), show(...rest));
  });
}

test("a field replaces the nearest prefix style as a whole and inherits an unset member", () => {
  const { show } = recorded("field_texts");
  const local = fact("InputDecorationTheme.data", { prefixStyle: { value: font(21) } });
  const own = fact("InputDecoration.prefixStyle", { fontWeight: { value: 700 } });
  assert.deepEqual(show(own, local), show(own));
  assert.deepEqual(
    show(local, fact("TextField.decoration", { prefixStyle: { value: null } })),
    show(local),
  );
  assert.ok(
    part(show(local), "prefix").some((d) => d.property === "fontSize" && d.value.value === 21),
  );
});
