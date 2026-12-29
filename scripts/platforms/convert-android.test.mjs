// Conversions of Android view attributes and Jetpack Compose inputs.
import assert from "node:assert/strict";
import test from "node:test";
import "./android-members.test.mts";
import "./android-drawable-fields.test.mts";
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import inputs from "../../rules/input/native-inputs/android.v1.json" with { type: "json" };
import named from "../../rules/input/native-values/android.v1.json" with { type: "json" };
import { sdkTheme } from "../../adapters/native-map/inputs.mts";
import { androidLayout } from "./android.mjs";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { companions, factsFor, formsOf, sampleTarget } from "./native-samples.mjs";

const from = {
  syntax: "inline",
  text: "test",
  location: { file: "test", line: 1, column: 1, start: 0, end: 4 },
};
const fact = (platform, path, value, unit, more = {}) => ({
  platform,
  path,
  value,
  unit,
  from,
  direction: "ltr",
  ...more,
});
const convert = (facts, options = {}) =>
  convertElement(facts, undefined, { unordered: facts[0].platform === "Android", ...options });
const all = (result) => [result, ...(result.parts ?? [])];
const styles = (result) => all(result).flatMap((part) => part.style);
const problems = (result) =>
  all(result).flatMap((part) => part.unresolvedStyle.map((item) => item.reason));

// Puts a value in the place that `@` marks.
const filled = (template, node) =>
  template === "@"
    ? node
    : template !== null && typeof template === "object"
      ? Array.isArray(template)
        ? template.map((item) => filled(item, node))
        : Object.fromEntries(
            Object.entries(template).map(([name, item]) => [name, filled(item, node)]),
          )
      : template;
// A fact of `use.path`. A `{value, unit}` at the top is the plain value of the input.
function factOf(platform, { path, value, size }, node) {
  const whole = filled(value, node);
  const plain =
    whole !== null &&
    typeof whole === "object" &&
    Object.hasOwn(whole, "value") &&
    Object.keys(whole).every((k) => k === "value" || k === "unit");
  const made = plain ? fact(platform, path, whole.value, whole.unit) : fact(platform, path, whole);
  return size ? { ...made, size } : made;
}

// A clip has no corner of its own as a share of the smaller side yet.
const gap = /no model property holds|share of its smaller side/;
// These named values say that nothing is drawn differently.
const inert = new Set([
  "androidx.compose.ui.graphics.vector.VectorKt.DefaultTintColor",
  "androidx.compose.ui.graphics.PaintingStyle.Companion.Fill",
]);

test("every named value and every call converts in an input that takes it", () => {
  const failures = [];
  for (const { platform, values, calls } of named.platforms) {
    const theme = platform === "Compose" ? sdkTheme("Compose", "light") : {};
    const run = (path, use, options) => {
      if (!use) return failures.push(platform + "/" + path + ": no use");
      const result = convert([factOf(platform, use, { api: path })], options);
      const found = problems(result).filter((reason) => !gap.test(reason));
      if (inert.has(path) || (problems(result).length && !found.length)) return;
      if (found.length || !styles(result).length)
        failures.push(platform + "/" + path + ": " + (problems(result)[0] ?? "sets nothing"));
    };
    for (const group of values)
      for (const [path, node] of Object.entries(group.values)) {
        if (group.theme) {
          const missing = problems(convert([factOf(platform, group.use, { api: path })]));
          if (!/theme sets/.test(missing[0])) failures.push(path + ": a theme value was assumed");
        }
        run(path, group.use, {
          values: group.theme ? { ...theme, [path]: node ?? group.sample } : theme,
        });
      }
    for (const [path, call] of Object.entries(calls)) {
      const result = call.use && convert([factOf(platform, call.use)], { values: theme });
      if (!result) failures.push(path + ": no use");
      else if (
        problems(result).some((reason) => !gap.test(reason)) ||
        !(styles(result).length || problems(result).length)
      )
        failures.push(path + ": " + (problems(result)[0] ?? "sets nothing"));
    }
  }
  assert.deepEqual(failures, []);
});

const rules = new Map(registry.entries.map((entry) => [entry.input, entry]));
// Complete sample facts of the entry that defines an input. The first item is the input.
function sampleOf(input, more = {}) {
  const [{ entry, others: chosen, parent }] = formsOf(rules.get(input));
  const [{ with: others = [], ...own }] = factsFor(entry);
  return [own, ...others, ...chosen, ...companions(entry)].map((item) => ({
    direction: "ltr",
    parent,
    owner: own.owner,
    platform: own.platform,
    from,
    ...item,
    ...more,
  }));
}
const pairs = (list) => list.map(({ property, value }) => ({ property, value }));
// Without an order the converter takes each fact alone, and not what a whole layer adds.
const alone = (facts) => convert(facts, { unordered: true });

test("every alias converts like the input that defines it", () => {
  const failures = [];
  let count = 0;
  for (const { platform, aliases } of inputs.platforms)
    for (const { as, on, state, part, inputs: paths } of aliases) {
      const rule = rules.get(platform + "/" + as);
      // One field of a layer or a shadow only converts together with the others.
      if (rule.part) continue;
      const target = part ?? [rule.on, on].filter(Boolean).join("/");
      const reference = alone(sampleOf(rule.input));
      const wanted = pairs(sampleTarget(reference, rule.on)?.style ?? []);
      assert(wanted.length || (rule.noEffect && !problems(reference).length), rule.input);
      for (const path of paths) {
        count += 1;
        const [own, ...others] = sampleOf(rule.input);
        const result = alone([
          { ...own, path },
          ...others.map((item) => ({ ...item, on, state })),
        ]);
        const got = pairs(sampleTarget(result, target || undefined, state)?.style ?? []);
        if (JSON.stringify(got) !== JSON.stringify(wanted) || problems(result).length)
          failures.push(
            platform +
              "/" +
              path +
              " as " +
              as +
              ": " +
              JSON.stringify([got, problems(result)]).slice(0, 300),
          );
      }
    }
  assert.deepEqual(failures, []);
  assert(count > 600);
});

// The functions that return a value object have their own parameters, which the test of the
// named values covers.
test("a style resource and a value object pass each member to its own input", () => {
  const failures = [];
  const functions = new Set(
    named.platforms.flatMap(({ platform, calls }) =>
      Object.keys(calls).map((path) => platform + "/" + path),
    ),
  );
  for (const { platform, bundles } of inputs.platforms)
    for (const { of, on, inputs: paths } of bundles) {
      const from = platform + "/" + of + ".";
      const rule = platform === "Android" ? rules.get(from + "textColor") : undefined;
      const alias = inputs.platforms
        .find((group) => group.platform === platform)
        .aliases.find(
          (group) =>
            !group.part &&
            group.inputs.some((path) => path.startsWith(of + ".")) &&
            !rules.get(platform + "/" + group.as).part,
        );
      const own = registry.entries.find(
        (entry) => entry.input.startsWith(from) && !entry.part && entry.writes?.length !== 0,
      );
      const input = rule ?? (alias ? rules.get(platform + "/" + alias.as) : own);
      const member = rule
        ? "textColor"
        : (alias ? alias.inputs.find((path) => path.startsWith(of + ".")) : own?.input)
            ?.split(".")
            .at(-1);
      if (!input) {
        // Its members are value objects themselves.
        if (
          !inputs.platforms.some((group) =>
            group.bundles.some((b) => b.inputs.some((path) => path.startsWith(of + "."))),
          )
        )
          failures.push(of + ": no member");
        continue;
      }
      const [{ value, unit }, ...others] = sampleOf(input.input);
      if (others.length) continue;
      const known = values(platform);
      for (const path of paths.filter((path) => !functions.has(platform + "/" + path))) {
        const result = convert([fact(platform, path, { [member]: { value, unit } })], {
          values: known,
        });
        const found = all(result).some(
          (part) => (part.on ?? "").startsWith(on ?? "") && part.style.length,
        );
        if (!found) failures.push(path + "." + member + ": " + problems(result)[0]);
      }
    }
  assert.deepEqual(failures, []);
});
const values = (platform) => (platform === "Compose" ? sdkTheme("Compose", "light") : {});

const dp = (value) => ({ value, unit: "dp" });
const sp = (value) => ({ value, unit: "sp" });
const v = (value) => ({ value });
const len = (value, unit = "dp") => ({ kind: "length", value, unit });
const color = (value) => ({ kind: "color", value });
const word = (value) => ({ kind: "keyword", value });
const number = (value) => ({ kind: "number", value });
const winner = (result, property) =>
  result.style.findLast((item) => item.property === property)?.value;
const winners = (result, ...properties) =>
  Object.fromEntries(properties.map((name) => [name, winner(result, name)]));
const attributes = (list, more) =>
  convert(list.map(([name, value, unit]) => fact("Android", "R.attr." + name, value, unit, more)));
const chain = (list, options) =>
  convert(
    list.map(([path, value, unit]) => fact("Compose", "androidx.compose." + path, value, unit)),
    { values: sdkTheme("Compose", "light"), ...options },
  );
const api = (path, args) => ({ api: "androidx.compose." + path, ...(args ? { args } : {}) });
const rounded = (size) => api("foundation.shape.RoundedCornerShapeKt.RoundedCornerShape", { size });

test("physical Android sides need the text direction unless both sides are equal", () => {
  const margins = [
    ["layout_marginLeft", 8, "dp"],
    ["layout_marginRight", 4, "dp"],
  ];
  assert.deepEqual(winners(attributes(margins), "marginStart", "marginEnd"), {
    marginStart: len(8),
    marginEnd: len(4),
  });
  assert.deepEqual(winners(attributes(margins, { direction: "rtl" }), "marginStart", "marginEnd"), {
    marginStart: len(4),
    marginEnd: len(8),
  });
  const unknown = attributes(margins, { direction: undefined });
  assert.deepEqual(unknown.style, []);
  assert(problems(unknown).every((reason) => /text direction/.test(reason)));
  const equal = attributes([margins[0], ["layout_marginRight", 8, "dp"]], { direction: undefined });
  assert.deepEqual(winners(equal, "marginStart", "marginEnd"), {
    marginStart: len(8),
    marginEnd: len(8),
  });
});

test("a shape drawable strokes the middle of its outline", () => {
  // GradientDrawable insets the rectangle by half the stroke and rounds that inset outline.
  const result = attributes([
    [
      "background",
      {
        drawable: "shape",
        solid: [255, 255, 255, 255],
        corners: { radius: dp(8) },
        stroke: { width: dp(1), color: [0, 1, 254, 255] },
      },
    ],
  ]);
  assert.deepEqual(problems(result), []);
  assert.deepEqual(winner(result, "background"), color("#ffffffff"));
  assert.deepEqual(winner(result, "borderTopLeftRadius"), len(8.5));
  assert.equal(winner(result, "boxShadow").value, "inset 0px 0px 0px 1px #0001feff");
});

test("Android views raise, turn and fit their text as the SDK documents", () => {
  // View: "The visual z position of this view" is elevation plus translationZ.
  assert.deepEqual(
    winner(
      attributes([
        ["elevation", 4, "dp"],
        ["translationZ", 2, "dp"],
      ]),
      "elevation",
    ),
    len(6),
  );
  // R.attr lightY, lightZ and lightRadius: the window has the light that casts the shadow.
  assert.equal(winner(attributes([["elevation", 4, "dp"]]), "elevationLight").value, "window");
  // The default camera is 8 inches of 72 points away (Sk3DView).
  assert.deepEqual(winner(attributes([["rotationX", 30]]), "transform").operations, [
    { rotate3d: { x: 1, y: 0, z: 0, degrees: 30 } },
    { perspective: { distance: { value: 576, unit: "px" } } },
  ]);
  // TextView: autosize runs from 12sp to 112sp by default.
  const auto = attributes([
    ["autoSizeTextType", "uniform"],
    ["autoSizeMaxTextSize", 40, "sp"],
  ]);
  assert.deepEqual(winners(auto, "textFit", "textFitMinimumSize", "textFitMaximumSize"), {
    textFit: word("grow-shrink"),
    textFitMinimumSize: len(12, "sp"),
    textFitMaximumSize: len(40, "sp"),
  });
  // An attribute of the view wins over the same one in its text appearance.
  const text = attributes([
    ["textAppearance", { textColor: v([1, 2, 3, 255]), textSize: sp(20) }],
    ["textSize", 14, "sp"],
  ]);
  assert.deepEqual(winners(text, "color", "fontSize"), {
    color: color("#010203ff"),
    fontSize: len(14, "sp"),
  });
});

test("an Android state list gives each state its first matching item", () => {
  const result = attributes([
    [
      "textColor",
      {
        selector: [
          { states: ["-enabled"], value: [1, 1, 1, 255] },
          { states: ["pressed"], value: [2, 2, 2, 255] },
          { states: [], value: [3, 3, 3, 255] },
        ],
      },
    ],
  ]);
  assert.deepEqual(
    all(result).map(({ state, style }) => [state, style[0].value.value]),
    [
      [undefined, "#030303ff"],
      ["disabled", "#010101ff"],
      ["pressed", "#020202ff"],
    ],
  );
});

test("Android XML reads owners, containers, flags and theme attributes", () => {
  const xml = `<LinearLayout xmlns:a="http://schemas.android.com/apk/res/android" a:orientation="vertical"
  a:layoutDirection="rtl" a:gravity="center_horizontal" a:background="?android:attr/colorBackground">
  <TextView a:layout_gravity="left" a:gravity="center" a:textStyle="italic|bold" a:singleLine="true"
    a:layout_marginLeft="8dp" a:background="@null" a:textColor="?colorPrimary"/>
  <EditText a:inputType="textPassword" a:hint="x"/>
  <Switch a:checked="true" a:thumbTint="#ff0000"/>
</LinearLayout>`;
  const [root, text, field, toggle] = androidLayout("l.xml", xml, {
    values: { "R.attr.colorBackground": v([1, 2, 3, 255]) },
  });
  assert.deepEqual(winners(root, "direction", "alignItems", "background"), {
    direction: word("column"),
    alignItems: word("center"),
    background: color("#010203ff"),
  });
  assert.deepEqual(
    winners(text, "alignSelf", "textAlign", "fontWeight", "fontStyle", "maxLines", "marginEnd"),
    {
      alignSelf: word("end"),
      textAlign: word("center"),
      fontWeight: number(700),
      fontStyle: word("italic"),
      maxLines: number(1),
      marginEnd: len(8),
    },
  );
  assert.deepEqual(
    text.unresolvedStyle.map((item) => item.text),
    ['a:textColor="?colorPrimary"'],
  );
  assert.deepEqual(winner(field, "textMask"), word("disc"));
  assert.equal(field.attributes["http://schemas.android.com/apk/res/android hint"], "x");
  assert.equal(toggle.control.kind, "switch");
  assert.deepEqual(winner(toggle, "controlThumbColor"), color("#ff0000ff"));
});

test("Compose modifiers convert in the order of the chain", () => {
  const PADDING = "foundation.layout.PaddingKt.padding";
  const BACKGROUND = "foundation.BackgroundKt.background";
  const SIZE = "foundation.layout.SizeKt.";
  const ink = { color: v([1, 2, 3, 255]) };
  // Padding before the background lies outside it.
  const box = chain([
    [PADDING, { all: dp(8) }],
    [BACKGROUND, ink],
    [PADDING, { all: dp(4) }],
  ]);
  assert.deepEqual(winners(box, "marginTop", "paddingTop", "background"), {
    marginTop: len(8),
    paddingTop: len(4),
    background: color("#010203ff"),
  });
  // `alpha` only reaches what comes after it.
  assert.deepEqual(
    winner(
      chain([
        ["ui.draw.AlphaKt.alpha", 0.5],
        ["ui.draw.AlphaKt.alpha", 0.5],
        [BACKGROUND, ink],
      ]),
      "opacity",
    ),
    number(0.25),
  );
  assert.match(
    problems(
      chain([
        [BACKGROUND, ink],
        ["ui.draw.AlphaKt.alpha", 0.5],
      ]),
    )[0],
    /wrapper node/,
  );
  // An outer exact size fixes the constraints of the inner ones, and `requiredSize` ignores them.
  const sizes = chain([
    [SIZE + "fillMaxWidth", { fraction: v(1) }],
    [SIZE + "widthIn", { max: dp(600) }],
  ]);
  assert.deepEqual(pairs(sizes.style), [{ property: "width", value: word("fill") }]);
  const limited = chain([
    [SIZE + "widthIn", { max: dp(600) }],
    [SIZE + "fillMaxWidth", { fraction: v(1) }],
  ]);
  assert.deepEqual(winners(limited, "maxWidth", "width"), {
    maxWidth: len(600),
    width: word("fill"),
  });
  const required = chain([
    [SIZE + "size", { size: dp(40) }],
    [SIZE + "requiredSize", { size: dp(80) }],
  ]);
  assert.deepEqual(required.style, []);
  assert(problems(required).some((reason) => /overflows/.test(reason)));
  // Each call adds a track.
  const GRID = "foundation.layout.GridConfigurationScope.";
  assert.deepEqual(
    winner(
      chain([
        [GRID + "column", 40, "dp"],
        [GRID + "column", { fr: 1 }],
      ]),
      "gridTemplateColumns",
    ).tracks,
    [dp(40), { fr: 1 }],
  );
  // A percentage counts from the space the gaps leave: 0.25 × (size − 2 × 8dp).
  const quarter = { api: "androidx.compose.foundation.layout.GridTrackSize.Companion.Percentage", args: { value: { value: 0.25 } } };
  const share = { value: 25, unit: "percent" };
  const columns = [[GRID + "column", quarter], [GRID + "column", { fr: 1 }], [GRID + "column", quarter]];
  assert.deepEqual(winner(chain([...columns, [GRID + "columnGap", 8, "dp"]]), "gridTemplateColumns").tracks, [
    { sum: [share, dp(-4)] },
    { fr: 1 },
    { sum: [share, dp(-4)] },
  ]);
  assert.deepEqual(winner(chain(columns), "gridTemplateColumns").tracks, [share, { fr: 1 }, share]);
});

test("Compose values follow the SDK: colors, shapes, tonal surfaces and text styles", () => {
  const M3 = "material3.";
  // Color(0xFF6750A4) reads 32 bits as alpha, red, green and blue.
  assert.deepEqual(
    winner(
      chain([
        ["ui.text.TextStyle.color", api("ui.graphics.ColorKt.Color", { color: v(0xff6750a4) })],
      ]),
      "color",
    ),
    color("#6750a4ff"),
  );
  // Alpha (4.5 ln(3 + 1) + 2) / 100 of the tint #6750a4 over the surface #fef7ff.
  const tonal = chain([
    [
      "foundation.style.AppearanceScope.background",
      api(M3 + "ColorSchemeKt.surfaceColorAtElevation", { elevation: dp(3) }),
    ],
  ]);
  assert.deepEqual(winner(tonal, "background"), color("#f2e9f8ff"));
  // The baseline scheme: primary #6750a4 and onPrimary #ffffff.
  const button = chain([[M3 + "ButtonDefaults.buttonColors", {}]]);
  assert.deepEqual(winners(button, "background", "color"), {
    background: color("#6750a4ff"),
    color: color("#ffffffff"),
  });
  assert(button.parts.some((part) => part.state === "disabled"));
  // Body large: 16sp on 24sp lines with 0.5sp tracking.
  const TEXT = M3 + "TextKt.Text";
  const text = chain([
    [TEXT, { style: api(M3 + "Typography.bodyLarge"), color: v([1, 2, 3, 255]) }],
  ]);
  assert.deepEqual(
    winners(
      text,
      "color",
      "fontSize",
      "lineHeight",
      "letterSpacing",
      "leadingDistribution",
      "fontExtentPadding",
    ),
    {
      color: color("#010203ff"),
      fontSize: len(16, "sp"),
      lineHeight: len(24, "sp"),
      letterSpacing: len(0.5, "sp"),
      leadingDistribution: number(0.5),
      fontExtentPadding: word("none"),
    },
  );
  const themeless = chain([[TEXT, { style: api(M3 + "Typography.bodyLarge") }]], { values: {} });
  assert.deepEqual([themeless.style, problems(themeless).length], [[], 1]);
  // `border` draws inside the shape.
  const border = chain([
    [
      "foundation.BorderKt.border",
      { width: dp(2), color: v([1, 2, 3, 255]), shape: v(rounded(dp(8))) },
    ],
  ]);
  assert.deepEqual(
    winners(border, "outlineWidth", "outlineOffset", "outlineColor", "borderTopLeftRadius"),
    {
      outlineWidth: len(2),
      outlineOffset: len(-2),
      outlineColor: color("#010203ff"),
      borderTopLeftRadius: len(8),
    },
  );
  // A quarter of the smaller side, which a clip cannot hold.
  const quarter = v(rounded({ value: 25, unit: "percent" }));
  const share = chain([
    [
      "foundation.BackgroundKt.background",
      { color: v([1, 2, 3, 255]), shape: quarter },
    ],
  ]);
  assert.deepEqual(problems(share), []);
  const held = Object.fromEntries(styles(share).map(({ property, value }) => [property, value]));
  assert.deepEqual(held.borderTopLeftRadius, { kind: "length", value: 25, unit: "percent" });
  assert.equal(held.cornerRadiusBasis.value, "short-side");
  const clipped = chain([["ui.draw.ClipKt.clip", { shape: quarter }]]);
  assert(problems(clipped).some((reason) => gap.test(reason)));
});

test("a layout of shared elements paints their overlay at its own end", () => {
  const layout = chain([["animation.SharedTransitionScopeKt.SharedTransitionLayout", {}]]);
  assert.deepEqual([problems(layout), winner(layout, "topLayerScope")], [[], word("painted")]);
});

test("every field of a graphics layer converts together", () => {
  const LAYER = "ui.graphics.layer.GraphicsLayer.";
  const layer = chain([
    [LAYER + "scaleX", 2],
    [LAYER + "scaleY", 1],
    [LAYER + "rotationZ", 15],
    [LAYER + "translationX", 4, "px"],
  ]);
  assert.deepEqual(problems(layer), []);
  // RenderProperties multiplies the translation, the rotation and the scale, so the content
  // scales first.
  assert.deepEqual(winner(layer, "transform").operations, [
    { scale: { x: 2, y: 1 } },
    { rotate: { degrees: 15 } },
    { translate: { x: { value: 4, unit: "px" }, y: { value: 0, unit: "px" } } },
  ]);
});

test("the inputs, values and gaps of the Android files name each input once", () => {
  const seen = new Set(registry.entries.map((entry) => entry.input));
  for (const { platform, aliases, bundles, unconverted } of inputs.platforms)
    for (const group of [...aliases, ...bundles, ...unconverted])
      for (const path of group.inputs) {
        const input = platform + "/" + path;
        assert(!seen.has(input), input);
        seen.add(input);
        if (group.reason) assert(Object.hasOwn(registry.reasons, group.reason), input);
      }
});

test("Android popups, scroll bars, cursors, menu items and foregrounds follow R.attr", () => {
  // R.attr: overlapAnchor is "whether the popup window should overlap its anchor view";
  // verticalScrollbarPosition "determines which side the vertical scroll bar should be
  // placed on"; cursorVisible "makes the cursor visible (the default) or invisible".
  const one = (path, value, property) => winner(attributes([[path, value]]), property);
  assert.deepEqual(one("overlapAnchor", true, "anchorPlacement"), word("over"));
  assert.equal(problems((attributes([["overlapAnchor", false]]))).length, 0);
  assert.deepEqual(one("verticalScrollbarPosition", "left", "scrollbarPlacement"), word("left"));
  assert.deepEqual(one("verticalScrollbarPosition", "defaultPosition", "scrollbarPlacement"), word("auto"));
  assert.deepEqual(one("cursorVisible", false, "caretColor"), color("#00000000"));
  // showAsAction: `never` puts the item in the overflow menu, `always` in the bar; `ifRoom`
  // depends on the room the bar has.
  assert.deepEqual(one("showAsAction", "never", "slotPlacement"), word("overflow"));
  assert.deepEqual(one("showAsAction", "always", "slotPlacement"), word("end"));
  assert.equal(problems((attributes([["showAsAction", "ifRoom"]]))).length, 1);
  // foreground: "the drawable to draw over the content", as one layer over the whole box.
  const scrim = { kind: "fillLayers", layers: [{ paint: { kind: "solid", color: "#00000080" } }] };
  assert.deepEqual(one("foreground", [0, 0, 0, 128], "foregroundLayers"), scrim);
  const rounded = { drawable: "shape", solid: [0, 0, 0, 128], corners: { radius: dp(8) } };
  assert.equal(problems((attributes([["foreground", rounded]]))).length, 1);
  // View.setForegroundTintMode: "The default mode is SRC_IN", so the tint keeps the alpha.
  const layer = (...given) => {
    const { style, unresolvedStyle } = attributes([["foreground", [0, 0, 0, 128]], ...given]);
    assert.deepEqual(unresolvedStyle, []);
    return style.find((s) => s.property === "foregroundLayers").value;
  };
  assert.equal(layer(["foregroundTint", [255, 0, 0, 255]]).layers[0].paint.color, "#ff000080");
  const over = layer(["foregroundTint", [255, 0, 0, 128]], ["foregroundTintMode", "src_over"]);
  assert.equal(over.layers[0].paint.color, "#aa0000c0");
  // A color has no size of its own, so a gravity other than fill draws nothing.
  assert.deepEqual(layer(["foregroundGravity", "center"]), word("none"));
});

test("Compose tooltip and menu position providers name a side of the anchor", () => {
  // TooltipDefaults: `rememberTooltipPositionProvider(positioning: TooltipAnchorPosition,
  // spacingBetweenTooltipAndAnchor: Dp)`; Above "places the tooltip above the anchor", and the
  // spacing lies between the tooltip and the anchor, so it is the margin toward the anchor.
  const tooltip = "material3.TooltipDefaults.rememberTooltipPositionProvider";
  const placed = (positioning) =>
    chain([[tooltip, { positioning: v(positioning), spacingBetweenTooltipAndAnchor: dp(4) }]]);
  assert.deepEqual(winners(placed("Above"), "anchorPlacement", "marginBottom", "marginTop"), {
    anchorPlacement: word("top"),
    marginBottom: len(4),
    marginTop: undefined,
  });
  assert.deepEqual(winners(placed("Start"), "anchorPlacement", "marginEnd"), {
    anchorPlacement: word("start"),
    marginEnd: len(4),
  });
  // Left ignores the layout direction, so its gap is on the physical right side.
  assert.deepEqual(winners(placed("Left"), "anchorPlacement", "marginEnd"), {
    anchorPlacement: word("left"),
    marginEnd: len(4),
  });
  assert.equal(problems(placed("Left")).length, 0);
  // The deprecated providers place the tooltip as Above does.
  const plain = chain([["material3.TooltipDefaults.rememberPlainTooltipPositionProvider", { spacingBetweenTooltipAndAnchor: dp(8) }]]);
  assert.deepEqual(winners(plain, "anchorPlacement", "marginBottom"), {
    anchorPlacement: word("top"),
    marginBottom: len(8),
  });
  // MenuDefaults: `rememberDropdownMenuPopupPositionProvider(dropdownMenuAnchorPosition,
  // offset: DpOffset = DpOffset(0.dp, 0.dp))`; the offset moves the final position.
  const menu = "material3.MenuDefaults.rememberDropdownMenuPopupPositionProvider";
  const at = (position, x = 0) =>
    chain([[menu, { dropdownMenuAnchorPosition: v(position), "offset.x": dp(x), "offset.y": dp(0) }]]);
  assert.deepEqual(winner(at("Below"), "anchorPlacement"), word("bottom"));
  assert.deepEqual(winner(at("End"), "anchorPlacement"), word("end"));
  assert.equal(problems(at("Below", 8)).length, 1);
});

test("the minimum interactive size a Compose composition provides", () => {
  // developer.android.com LocalMinimumInteractiveComponentSize: Material 3 components that
  // take input grow their frame to it; 48.dp by default, and Dp.Unspecified (0) turns it off.
  const size = (value) =>
    winner(chain([["material3.InteractiveComponentSizeKt.LocalMinimumInteractiveComponentSize", value, "dp"]]),
      "minInteractiveSize");
  assert.deepEqual(size(48), len(48));
  assert.deepEqual(size(40), len(40));
});

test("textColorHighlight folds only the selection background onto the text", () => {
  const base = [["background", [255, 255, 255, 255]]];
  const omitted = attributes(base);
  assert.deepEqual(pairs(omitted.style), [{ property: "background", value: color("#ffffffff") }]);
  const tint = [0, 128, 255, 102];
  for (const entry of [
    ["textColorHighlight", tint],
    ["textAppearance", { textColorHighlight: v(tint) }],
  ]) {
    const result = attributes([...base, entry]);
    assert.deepEqual(problems(result), []);
    assert.equal(result.parts, undefined);
    assert.deepEqual(result.style.filter((item) => !item.when), omitted.style);
    assert.deepEqual(result.style.filter((item) => item.when).map(({ property, value, when }) =>
      [property, value, when]), [["background", color("#0080ff66"), { highlight: "selection" }]]);
  }
});

test("a drawable cannot leak paint or geometry into the text selection", () => {
  const shape = {
    drawable: "shape",
    solid: [17, 34, 51, 128],
    corners: { radius: dp(8) },
    stroke: { width: dp(2), color: [255, 0, 0, 255] },
  };
  const image = { drawable: "image", path: "res/drawable/hero.png" };
  const gradient = {
    drawable: "shape",
    gradient: { type: "linear", startColor: shape.solid, endColor: [0, 0, 0, 255] },
  };
  const handle = attributes([["textSelectHandle", shape]]);
  assert.deepEqual(problems(handle), []);
  assert.equal(handle.parts[0].on, "selectionHandle");
  assert.deepEqual(winner(handle.parts[0], "background"), color("#11223380"));
  assert.deepEqual(winner(handle.parts[0], "borderTopLeftRadius"), len(9));
  for (const value of [shape, image, gradient, [0, 0, 256, 255], [10, 20, 30], "@color/missing"]) {
    const result = attributes([["textColorHighlight", value]]);
    assert.deepEqual(result.style, []);
    assert.equal(result.parts, undefined);
    assert.equal(result.unresolvedStyle.length, 1);
  }
});

test("TextView highlight accepts XML colors and color references, including alpha", () => {
  const options = {
    values: { "R.attr.colorAccent": v([17, 34, 51, 128]) },
    resources: (ref) => ({
      "@color/accent": v([17, 34, 51, 128]),
      "@drawable/icon": v({ drawable: "image", path: "res/drawable/icon.xml" }),
    })[ref],
  };
  const read = (ref) => androidLayout("label.xml",
    `<TextView xmlns:a="http://schemas.android.com/apk/res/android" a:textColorHighlight="${ref}"/>`,
    options)[0];
  for (const ref of ["#80112233", "@color/accent", "?android:attr/colorAccent"]) {
    const result = read(ref);
    assert.deepEqual(problems(result), []);
    const selection = result.style.filter((item) => item.when?.highlight === "selection");
    assert.deepEqual(pairs(selection), [{ property: "background", value: color("#11223380") }]);
    assert(selection[0].from.text.includes(ref));
  }
  for (const ref of ["@color/missing", "@drawable/icon"]) {
    const result = read(ref);
    assert.equal(problems(result).length, 1);
    assert(!styles(result).some((item) => item.when?.highlight || item.from?.text.startsWith("a:textColorHighlight")));
  }
});

test("a bad foreground leaves the background and both source locations intact", () => {
  const background = { syntax: "inline", text: "background", location: { file: "screen.xml", line: 12, column: 3, start: 310, end: 320 } };
  const foreground = { syntax: "inline", text: "foreground", location: { file: "screen.xml", line: 13, column: 3, start: 330, end: 340 } };
  const result = convert([
    fact("Android", "R.attr.background", { drawable: "shape", solid: [0, 80, 120, 180] }, undefined, { from: background }),
    fact("Android", "R.attr.foreground", { drawable: "image", path: "../bad.png" }, undefined, { from: foreground }),
  ]);
  assert.deepEqual(result.style.map((entry) => entry.property), [
    "background", "borderTopLeftRadius", "borderTopRightRadius", "borderBottomRightRadius", "borderBottomLeftRadius",
  ]);
  for (const entry of result.style) assert.deepEqual(entry.from, background);
  assert.deepEqual(result.unresolvedStyle, [{
    ...foreground,
    reason: "The foreground is missing or not resolved, or its tint or gravity has no form in the model",
  }]);
});
