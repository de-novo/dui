// Resolved Flutter style facts take the same control path as the SDK calls
// recorded by the Flutter 3.50.4 host. No raw SDK text reaches the model.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertElements } from "../../scripts/platforms/convert.mjs";
import { controlTree, type ControlNode } from "./controls.mts";
import { withFlutterStyles } from "./flutter.mts";

type Fact = Parameters<typeof convertElements>[0][number][number];
const location = { file: "controls.dart", line: 1, column: 1, start: 0, end: 8 };
const fact = (path: string, value: unknown): Fact => ({
  platform: "Flutter",
  path,
  value,
  from: { syntax: "inline", text: path, location },
});
const build = (type: string, args: object, ...facts: Fact[]) =>
  controlTree(
    { platform: "flutter", type, arguments: args, location, facts },
    (row) => convertElements([row])[0],
  );
const numbers = (node: ControlNode) =>
  (node.control as { numbers?: Record<string, number> })?.numbers ?? {};
const style = (node: ControlNode, name: string) =>
  node.style
    ?.slice()
    .reverse()
    .find((d) => d.property === name);
const value = (node: ControlNode, name: string) => style(node, name)?.value.value;
const call = (type: string, args: object = {}) => ({ type, arguments: args });
const dp = (n: number) => ({ value: n, unit: "dp" });
const frame = (type: string, kind: string, ...facts: Fact[]) =>
  withFlutterStyles({ platform: "flutter", type, facts }, kind);
const sliderFact = (name: string, item: unknown) => fact("material.SliderThemeData." + name, item);

for (const range of [false, true]) {
  const cls = range ? "RangeSlider" : "Slider";
  const type = "material." + cls;
  const args = range
    ? {
        values: call("material.RangeValues", { start: 0.25, end: 0.75 }),
        divisions: 4,
        onChanged: true,
      }
    : { value: 0.5, divisions: 4, onChanged: true };
  const member = (key: string) => (range ? "range" + key : key[0].toLowerCase() + key.slice(1));
  test(cls + " takes the correct family of track, thumb, tick, overlay and label shapes", () => {
    for (const radius of [0, 5.5, 14]) {
      const shapes = {
        [member("TrackShape")]: call("material.Rectangular" + cls + "TrackShape"),
        [member("ThumbShape")]: call("material.Round" + cls + "ThumbShape", {
          enabledThumbRadius: radius,
          elevation: 2,
        }),
        [member("TickMarkShape")]: call("material.Round" + cls + "TickMarkShape", {
          tickMarkRadius: 1.5,
        }),
        [member("ValueIndicatorShape")]: call("material.Drop" + cls + "ValueIndicatorShape"),
        overlayShape: call("material.RoundSliderOverlayShape", { overlayRadius: 18 }),
      };
      const fields = Object.entries(shapes);
      const data = Object.fromEntries(fields.map(([name, v]) => [name, { value: v }]));
      const raw = build(type, { ...args, ...shapes });
      const direct = build(type, args, ...fields.map(([name, v]) => sliderFact(name, v)));
      assert.deepEqual(direct.control, raw.control);
      for (const holder of ["material.SliderTheme.data", "material.ThemeData.sliderTheme"]) {
        const node = build(type, args, fact(holder, data));
        assert.deepEqual(node.control, raw.control);
        assert.equal(numbers(node)["thumb-radius"], radius);
        assert.equal(numbers(node)["thumb-elevation"], 2);
        assert.equal(numbers(node)["overlay-radius"], 18);
        assert.equal(numbers(node)["tick-radius"], 1.5);
        assert.equal(numbers(node)["track-rectangular"], 1);
        assert.equal(numbers(node)["label-drop"], 1);
      }
    }
    const thumb = sliderFact(
      member("ThumbShape"),
      call("material.Round" + cls + "ThumbShape", {
        enabledThumbRadius: dp(8),
        disabledThumbRadius: dp(3),
      }),
    );
    assert.equal(numbers(build(type, args, thumb))["thumb-radius"], 8);
    assert.equal(numbers(build(type, { ...args, onChanged: null }, thumb))["thumb-radius"], 3);
    assert.deepEqual(
      build(type, args, sliderFact(member("ThumbShape"), null)).control,
      build(type, args).control,
    );
    for (const wrong of [
      call("notFlutter.Round" + cls + "ThumbShape"),
      call(range ? "material.RoundSliderThumbShape" : "material.RoundRangeSliderThumbShape"),
      call("material.Round" + cls + "ThumbShape", {
        enabledThumbRadius: { value: 12, unit: "px" },
      }),
    ]) {
      const invalid = sliderFact(member("ThumbShape"), wrong);
      const node = build(type, args, invalid);
      assert.deepEqual(node.control, build(type, args).control);
      assert.ok(node.unresolvedStyle?.some((d) => d.text === invalid.from.text));
    }
  });
}

test("a nearer slider theme replaces the app theme and the widget controls its year", () => {
  const args = { value: 0.25, onChanged: true };
  const app = fact("material.ThemeData.sliderTheme", {
    thumbShape: { value: call("material.RoundSliderThumbShape", { enabledThumbRadius: 8 }) },
    year2023: { value: false },
  });
  const local = fact("material.SliderTheme.data", { trackGap: dp(4) });
  for (const row of [
    [app, local],
    [local, app],
  ]) {
    assert.deepEqual(
      build("material.Slider", args, ...row).control,
      build("material.Slider", { ...args, trackGap: 4 }).control,
    );
  }
  const current = build("material.Slider", { ...args, year2023: true }, app);
  assert.equal(numbers(current)["thumb-radius"], 8);
  assert.equal(numbers(current)["year-2024"], undefined);
  const wrong = frame("material.Slider", "range-slider", app);
  assert.equal(wrong.facts?.[0], app);
  assert.equal(frame("app.Slider", "slider", app).facts?.[0], app);
});

type Tree = { type: string; arguments: object; facts: Pick<Fact, "path" | "value" | "unit">[] };
const host: Record<string, { tree: Tree }> = JSON.parse(
  readFileSync(
    new URL("../../rules/controls/measured/flutter-styles.v1.json", import.meta.url),
    "utf8",
  ),
).cases;
for (const name of ["slider_theme", "slider_off"]) {
  test(name + " retains the recorded state, source and colors when grouped", () => {
    const tree = host["part." + name + "-material3"].tree;
    const inputs = tree.facts.map((f) => ({ ...fact(name, f.value), ...f }));
    const theme = inputs.filter((f) => f.path.startsWith("material.SliderThemeData."));
    assert.ok(theme.length);
    const other = inputs.filter((f) => !theme.includes(f));
    const data = Object.fromEntries(theme.map((f) => [f.path.split(".")[2], { value: f.value }]));
    const grouped = { ...fact("material.SliderTheme.data", data), from: theme[0].from };
    const index = inputs.indexOf(theme[0]);
    other.splice(index, 0, grouped);
    const node = build(tree.type, tree.arguments, ...other);
    assert.deepEqual(node, build(tree.type, tree.arguments, ...inputs));
    assert.ok(
      node.control?.parts?.some(
        (p) => p.part === "thumb" && p.style.some((d) => d.from.text === name),
      ),
    );
  });
}

const primary = [10, 20, 30, 180];
const contrast = [50, 60, 70, 255];
const button = (name: string, ...facts: Fact[]) =>
  build("cupertino.CupertinoButton" + name, { child: "A", onPressed: true }, ...facts);
const themeFact = (key: string, v: unknown) => fact("cupertino.CupertinoThemeData." + key, v);
test("CupertinoButton selects the appropriate foreground and applies the tinted alpha once", () => {
  for (const owner of [
    "cupertino.CupertinoThemeData",
    "cupertino.NoDefaultCupertinoThemeData",
    "material.MaterialBasedCupertinoThemeData",
  ]) {
    const input = fact(owner + ".primaryContrastingColor", contrast);
    const filled = button(".filled", input);
    assert.equal(value(filled, "color"), "#323c46ff");
    assert.deepEqual(style(filled, "color")?.from, input.from);
    assert.equal(value(button("", input), "color"), undefined);
    const own = fact("cupertino.CupertinoButton.foregroundColor", [0, 1, 2, 255]);
    assert.equal(value(button(".filled", own, input), "color"), "#000102ff");
    assert.equal(value(button(".filled", input, own), "color"), "#000102ff");
  }
  const paint = themeFact("primaryColor", primary);
  assert.equal(value(button(".filled", paint), "background"), "#0a141eff");
  assert.equal(value(button("", paint), "color"), "#0a141eb4");
  for (const [mode, alpha] of [
    ["light", "1f"],
    ["dark", "42"],
  ]) {
    const tinted = button(
      ".tinted",
      paint,
      fact("cupertino.NoDefaultCupertinoThemeData.brightness", mode),
    );
    assert.equal(value(tinted, "background"), "#0a141e" + alpha);
    assert.equal(value(tinted, "color"), "#0a141eb4");
  }
  assert.equal(value(button(".tinted", paint), "background"), undefined);
  const disabled = fact("cupertino.CupertinoButton.disabledColor", [1, 2, 3, 255]);
  assert.equal(
    value(
      build("cupertino.CupertinoButton.filled", { child: "A", onPressed: null }, paint, disabled),
      "background",
    ),
    "#010203ff",
  );
  assert.equal(value(button(".filled", paint, disabled), "background"), "#0a141eff");
});

test("size selects one action style without copying its color or inventing a fallback", () => {
  const small = fact("cupertino.CupertinoButton.sizeStyle", "CupertinoButtonSize.small");
  const text = (n: number) => ({ value: { fontSize: dp(n), color: { value: primary } } });
  for (const path of [
    "cupertino.CupertinoApp.theme",
    "cupertino.CupertinoTheme.data",
    "material.ThemeData.cupertinoOverrideTheme",
  ]) {
    const data = fact(path, {
      textTheme: { value: { actionTextStyle: text(22), actionSmallTextStyle: text(13) } },
      primaryContrastingColor: { value: contrast },
    });
    const node = button(".filled", small, data);
    assert.equal(value(node, "fontSize"), 13);
    assert.equal(value(node, "color"), "#323c46ff");
    assert.deepEqual(style(node, "fontSize")?.from, data.from);
    assert.equal(value(button(".filled", data), "fontSize"), 22);
    assert.equal(value(button(".filled", small), "fontSize"), undefined);
    assert.equal(
      value(button(".filled", data, fact(small.path, "app.size.small")), "fontSize"),
      undefined,
    );
    assert.equal(frame("app.CupertinoButton", "button", data).facts?.[0], data);
  }
});

const border = (type: string, n: number) =>
  call("material." + type, {
    borderSide: call("painting.BorderSide", { width: dp(2), color: contrast }),
    borderRadius: call("painting.BorderRadius.circular", { radius: n }),
  });
test("explicit state borders retain their own side and all circular corners", () => {
  const field = (...facts: Fact[]) =>
    build("material.TextField", { decoration: call("material.InputDecoration") }, ...facts);
  for (const type of ["OutlineInputBorder", "UnderlineInputBorder"]) {
    for (const n of [0, 7.5]) {
      const record = border(type, n);
      const direct = fact("material.InputDecoration.enabledBorder", record);
      const nested = fact("material.ThemeData.inputDecorationTheme", {
        enabledBorder: { value: record },
      });
      for (const input of [direct, nested]) {
        const node = field(input);
        for (const corner of ["TopLeft", "TopRight", "BottomLeft", "BottomRight"]) {
          assert.equal(value(node, "border" + corner + "Radius"), n);
        }
        if (type === "OutlineInputBorder") {
          assert.equal(value(node, "outlineWidth"), 2);
          assert.equal(value(node, "outlineColor"), "#323c46ff");
          assert.deepEqual(style(node, "outlineWidth")?.from, input.from);
        } else assert.ok(style(node, "boxShadow"));
      }
    }
  }
  const invalid = fact("material.InputDecoration.enabledBorder", border("UnknownInputBorder", 5));
  assert.ok(field(invalid).unresolvedStyle?.some((d) => d.text === invalid.from.text));
  const labelled = build(
    "material.TextField",
    { decoration: call("material.InputDecoration", { labelText: "Title" }) },
    fact(invalid.path, border("OutlineInputBorder", 5)),
  );
  assert.equal(value(labelled, "outlineWidth"), undefined);
  assert.ok(labelled.unresolvedStyle?.length);
  assert.deepEqual(field().style, undefined);
});
