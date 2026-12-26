// Public Qt Quick 6.12.1 and Microsoft.UI.Xaml.Controls 1.8 receivers.
// These cases go through the Wasm host with the original SDK values.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertElements } from "../../scripts/platforms/convert.mjs";

const qt = "Qt/QtQuick.";
const win = "WinUI/Controls.";
const ink = "#804080ff";
const blue = "#1020ff";
const length = (value: number, unit = "dp") => ({ kind: "length", value, unit });
const keyword = (value: string) => ({ kind: "keyword", value });
type Output = ReturnType<typeof convertElements>[number];
function fact(input: string, value: unknown, options: object = {}) {
  const [platform, path] = input.split("/");
  return {
    platform,
    path,
    value,
    direction: "ltr",
    ...options,
    from: {
      syntax: "inline",
      text: input,
      location: {
        file: platform === "Qt" ? "view.qml" : "View.xaml",
        line: 1,
        column: 2,
        start: 1,
        end: 1 + input.length,
      },
    },
  };
}
function style(result: Output) {
  assert.deepEqual(result.unresolvedStyle, []);
  return Object.fromEntries(result.style.map(({ property, value }) => [property, value]));
}
const read = (input: string, value: unknown, options: object = {}) =>
  convertElements([[fact(input, value, options)]])[0];
function gap(result: Output) {
  assert.ok(result.unresolvedStyle.length);
  assert.ok(result.style.every(({ value }) => value.kind === "unresolved"));
}

type Write = { field?: string; fields?: Record<string, string>; property: string; kind: string };
const registry: { entries: { input: string; writes: Write[] }[] } = JSON.parse(
  readFileSync(new URL("../../rules/input/native.v1.json", import.meta.url), "utf8"),
);
const receivers = registry.entries.filter(
  ({ input }) => input.startsWith(qt) || input.startsWith(win),
);
const qtGradient = (color: string) => ({
  orientation: "Gradient.Horizontal",
  stops: [
    { position: 0, color },
    { position: 1, color: "#ffffff" },
  ],
});
const winGradient = (Color: string) => ({
  type: "LinearGradientBrush",
  StartPoint: { X: 0, Y: 0.5 },
  EndPoint: { X: 1, Y: 0.5 },
  GradientStops: [
    { Offset: 0, Color },
    { Offset: 1, Color: "#ffffff" },
  ],
});

// Exercise both real values in isolation. No type earns credit for an
// unrelated member left behind when the field under test is removed.
function pair(input: string, key: string): [unknown, unknown] {
  const owner = input.split(".").at(-1);
  switch (key) {
    case "color":
    case "border.color":
    case "Foreground":
    case "Background":
    case "BorderBrush":
      return [ink, blue];
    case "gradient":
      return [qtGradient(blue), qtGradient("#00ff00")];
    case "Background.GradientStops":
      return [winGradient(blue), winGradient("#00ff00")];
    case "horizontalAlignment":
      return [owner + ".AlignLeft", owner + ".AlignRight"];
    case "wrapMode":
      return [owner + ".NoWrap", owner + ".WrapAnywhere"];
    case "TextAlignment":
      return ["TextAlignment.Center", "TextAlignment.Right"];
    case "TextWrapping":
      return ["TextWrapping.NoWrap", "TextWrapping.Wrap"];
    case "Orientation":
      return ["Orientation.Horizontal", "Orientation.Vertical"];
    case "fillMode":
      return ["Image.PreserveAspectCrop", "Image.PreserveAspectFit"];
    case "Stretch":
      return ["Stretch.UniformToFill", "Stretch.Uniform"];
    case "font.family":
    case "FontFamily":
      return ["Inter", "Noto Sans"];
    case "FontWeight":
      return [{ Weight: 500 }, { Weight: 700 }];
    case "font.weight":
      return ["Font.Medium", "Font.Bold"];
    case "font.capitalization":
      return ["Font.AllLowercase", "Font.AllUppercase"];
    case "font.features":
      return [{ kern: 1 }, { kern: 0 }];
    case "font.variableAxes":
      return [{ wght: 410 }, { wght: 640 }];
    case "FontStyle":
      return ["Normal", "Italic"];
    case "smooth":
    case "font.bold":
    case "font.italic":
    case "font.underline":
    case "font.strikeout":
      return [true, false];
    default:
      return [2, 4];
  }
}

test("each desktop field changes its own typed output and disappears on removal", () => {
  assert.ok(receivers.some(({ input }) => input.startsWith(qt)));
  assert.ok(receivers.some(({ input }) => input.startsWith(win)));
  for (const { input, writes } of receivers) {
    const keys = new Set(
      writes.flatMap((w) => (w.field ? [w.field] : Object.values(w.fields ?? {}))),
    );
    for (const key of keys) {
      const [a, b] = pair(input, key);
      const options = { environment: { devicePixelRatio: 2, logicalDotsPerInchY: 96 } };
      const arg = (item: unknown) => fact(input, { [key]: item }, options);
      const original = arg(a);
      const [first, second, removed, wrong, malformed, other] = convertElements([
        [original],
        [arg(b)],
        [fact(input, {})],
        [arg({ value: a, unit: "not-a-unit" })],
        [arg({ invalid: "wrong type" })],
        [fact(input, { [key]: a }, { ...options, owner: "Other." + input.split(".").at(-1) })],
      ]);
      const label = input + " " + key;
      const before = style(first);
      const after = style(second);
      assert.deepEqual(style(removed), {}, label);
      assert.notDeepEqual(before, after, label);
      for (const row of [first, second]) {
        const properties = writes
          .filter((w) => w.field === key || Object.values(w.fields ?? {}).includes(key))
          .map((w) => w.property);
        assert.deepEqual(row.style.map((item) => item.property).sort(), properties.sort(), label);
        for (const item of row.style) assert.deepEqual(item.from, original.from, label);
      }
      gap(wrong);
      gap(malformed);
      gap(other);
    }
  }
});

test("Qt and WinUI solids, gradients and image scaling share model values", () => {
  const rectangle = qt + "Rectangle",
    border = win + "Border";
  const a = style(
    read(rectangle, { color: ink, radius: 7, topLeftRadius: 3, border: { color: blue } }),
  );
  const b = style(
    read(border, {
      Background: { type: "SolidColorBrush", Color: { A: 128, R: 64, G: 128, B: 255 } },
      BorderBrush: blue,
      CornerRadius: { TopLeft: 3, TopRight: 7, BottomRight: 7, BottomLeft: 7 },
    }),
  );
  assert.deepEqual(a, b);
  assert.deepEqual(a.background, { kind: "color", value: "#4080ff80" });
  assert.deepEqual(a.borderTopLeftRadius, length(3));
  assert.deepEqual(a.borderTopRightRadius, length(7));
  const fills = style(read(rectangle, { gradient: qtGradient(blue), color: ink }));
  assert.deepEqual(Object.keys(fills), ["fillLayers"]);
  assert.deepEqual(fills, style(read(border, { Background: winGradient(blue) })));
  assert.deepEqual(
    style(read(qt + "Image", { fillMode: "Image.PreserveAspectCrop" })),
    style(read(win + "Image", { Stretch: "UniformToFill" })),
  );
  for (const brush of [
    { ...winGradient(blue), SpreadMethod: "Repeat" },
    winGradient(ink),
    { ...winGradient(blue), EndPoint: { X: 1, Y: 1 } },
  ])
    gap(read(border, { Background: brush }));
});

test("resolved text properties keep their owner, state, measurement and position", () => {
  const q = qt + "Text",
    w = win + "TextBlock";
  const props = {
    font: { family: "Inter", pointSize: 12, weight: "Font.DemiBold", italic: true },
    color: ink,
  };
  const opts = { environment: { qtVersion: "6.12.1", logicalDotsPerInchY: 96 } };
  const text = style(read(q, props, opts));
  assert.deepEqual(
    text,
    style(
      read(w, {
        FontFamily: { Source: "Inter" },
        FontSize: 16,
        FontWeight: { Weight: 600 },
        FontStyle: "Italic",
        Foreground: ink,
      }),
    ),
  );
  assert.deepEqual(text.fontSize, length(16));
  assert.deepEqual(style(read(w, { CharacterSpacing: -30 })).letterSpacing, length(-0.03, "em"));
  assert.deepEqual(
    style(read(q, { lineHeightMode: "Text.FixedHeight", lineHeight: 18 })).lineHeight,
    length(18),
  );
  const input = fact(
    q,
    { font: { underline: true, strikeout: true } },
    { on: "caption", state: "hover" },
  );
  const [output] = convertElements([[input]]);
  assert.deepEqual(output.style, []);
  const [part] = output.parts ?? [];
  assert.equal(part.on, "caption");
  assert.equal(part.state, "hover");
  assert.deepEqual(part.style, [
    { property: "textDecorationLine", value: keyword("underline line-through"), from: input.from },
  ]);
  gap(read(q, props));
  gap(read(q, { font: { features: { liga: 0 } } }, { environment: { qtVersion: "6.5" } }));
  gap(read(q, { wrapMode: "TextEdit.WordWrap" }));
  gap(read(w, { FontStyle: "FontStyle.Oblique" }));
});

test("explicit directions and themes select only their own members", () => {
  const border = win + "Border";
  const themeDictionaries = { Light: { Ink: blue }, Dark: { Ink: ink } };
  const paint = { Background: { ThemeResource: "Ink" } };
  for (const [requestedTheme, value] of [
    ["Light", "#1020ffff"],
    ["Dark", "#4080ff80"],
  ]) {
    const set = style(read(border, paint, { environment: { requestedTheme, themeDictionaries } }));
    assert.deepEqual(set.background, { kind: "color", value });
  }
  gap(read(border, paint, { environment: { themeDictionaries } }));
  gap(
    read(border, paint, {
      environment: { requestedTheme: "Dark", themeDictionaries: { Light: { Ink: blue } } },
    }),
  );
  const physical = { Padding: { Left: 0, Right: 6, Top: 2, Bottom: 5 } };
  const rtl = style(read(border, physical, { direction: "rtl" }));
  assert.deepEqual(rtl.paddingEnd, length(0));
  assert.deepEqual(rtl.paddingStart, length(6));
  assert.deepEqual(
    rtl,
    style(
      read(
        qt + "Row",
        { padding: 2, bottomPadding: 5, leftPadding: 0, rightPadding: 6 },
        { direction: "rtl" },
      ),
    ),
  );
  gap(read(border, physical, { direction: undefined }));
  gap(read(border, { Padding: { Left: 2, Right: 3 } }));
  gap(read(win + "Image", { CornerRadius: 3 }));
  gap(read(qt + "Rectangle", { border: { width: 3, pixelAligned: true } }));
});

test("grouped declarations use the measured screen and preserve per-property precedence", () => {
  const text = qt + "Text";
  const size = { font: { pointSize: 12 } };
  for (const [logicalDotsPerInchY, px] of [
    [96, 16],
    [144, 24],
  ]) {
    assert.deepEqual(style(read(text, size, { environment: { logicalDotsPerInchY } })), {
      fontSize: length(px),
    });
  }
  const kern = (value: number) => ({ kind: "fontFeatures", settings: [{ tag: "kern", value }] });
  assert.deepEqual(style(read(text, { font: { kerning: false } })), { fontFeatures: kern(0) });
  assert.deepEqual(style(read(text, { font: { kerning: false, features: { kern: 1 } } })), {
    fontFeatures: kern(1),
  });
  const tagged = style(
    read(text, {
      font: { features: { liga: 1 }, kerning: false, variableAxes: { wght: 700, wdth: 80 } },
    }),
  );
  assert.deepEqual(tagged.fontFeatures, {
    kind: "fontFeatures",
    settings: [
      { tag: "kern", value: 0 },
      { tag: "liga", value: 1 },
    ],
  });
  assert.deepEqual(tagged.fontVariationAxes, {
    kind: "fontVariationAxes",
    axes: [
      { tag: "wdth", value: 80, origin: "explicit" },
      { tag: "wght", value: 700, origin: "explicit" },
    ],
  });
  gap(read(text, { font: { kerning: 1 } }));
  gap(read(text, { font: { features: { liga: 4294967296 } } }));
  const grid = style(read(qt + "Grid", { rowSpacing: 0, spacing: 8 }));
  assert.deepEqual(grid, { rowGap: length(0), columnGap: length(8) });
  assert.deepEqual(grid, style(read(win + "Grid", { ColumnSpacing: 8, RowSpacing: 0 })));
  const rectangle = qt + "Rectangle";
  const stroke = { border: { width: 1, pixelAligned: true } };
  assert.deepEqual(style(read(rectangle, stroke, { environment: { devicePixelRatio: 1.5 } })), {
    borderWidth: length(2 / 1.5),
  });
  assert.deepEqual(style(read(rectangle, { border: { width: 1, pixelAligned: false } })), {
    borderWidth: length(1),
  });
  gap(read(rectangle, { border: { pixelAligned: true } }));
});
