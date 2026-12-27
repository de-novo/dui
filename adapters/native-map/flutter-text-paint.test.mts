// Flutter 3.50.4 painting/text_style.dart and dart:ui Shadow, TextDecoration.
import assert from "node:assert/strict";
import test from "node:test";
import { convertCase } from "../../scripts/platforms/surroundings-proofs.mjs";
import { convertElements } from "../../scripts/platforms/convert.mjs";

const text = "widgets.Text.style";
const defaults = "widgets.DefaultTextStyle.style";
const leaf = "painting.TextStyle.";
const ink = [1, 2, 3, 255];
const clear = [0, 0, 0, 0];
const plain = (value: unknown) => ({ value });
const dp = (value: unknown) => ({ value, unit: "dp" });
const word = (value: string) => ({ kind: "keyword", value });
const color = (value: string) => ({ kind: "color", value });
const length = (value: number) => ({ kind: "length", ...dp(value) });
const fill = (value: unknown) => ({ style: plain("fill"), color: plain(value) });
const combine = (...items: unknown[]) => ({
  api: "dart:ui.TextDecoration.TextDecoration.combine",
  args: { decorations: plain(items) },
});
const shadow = (args: object) => ({ api: "dart:ui.Shadow.Shadow.new", args });
const offset = { dx: -2, dy: 1 };
const resolved = { offset, color: ink, blurSigma: 2.5 };
const constructed = shadow({ offset: plain(offset), color: plain(ink), blurRadius: dp(2) });
const layer = (blur: number) => ({ x: dp(-2), y: dp(1), blur: dp(blur), color: "#010203ff" });
const shadows = { kind: "textShadows", layers: [layer(5), layer(3.3094)] };
type Row = Parameters<typeof convertCase>[0]["facts"][number];
const read = (facts: Row[], around: Row[] = []) =>
  convertCase({ platform: "Flutter", facts, around });

test("direct declarations and compound text paints agree on the same ink and shadow stack", () => {
  const expected = [
    {
      style: [
        ["color", color("#010203ff")],
        ["background", color("#00000000")],
        ["textShadow", shadows],
        ["textDecorationLine", word("underline overline")],
        ["textDecorationColor", color("#010203ff")],
        ["textDecorationStyle", word("wavy")],
        ["textDecorationThickness", length(1)],
      ],
    },
  ];
  const lines = combine(
    "overline",
    "none",
    { api: "dart:ui.TextDecoration.underline" },
    "overline",
  );
  const layers = [resolved, constructed];
  assert.deepEqual(
    read([
      [leaf + "foreground", fill(ink)],
      [leaf + "background", fill(clear)],
      [leaf + "shadows", layers, { unit: "dp" }],
      [leaf + "decoration", lines],
      [leaf + "decorationColor", ink],
      [leaf + "decorationStyle", "wavy"],
      [leaf + "decorationThickness", 1, { unit: "dp" }],
    ]),
    expected,
  );
  for (const path of [text, defaults]) {
    const effects = {
      shadows: dp(layers),
      decoration: plain(lines),
      decorationColor: plain(ink),
      decorationStyle: plain("wavy"),
      decorationThickness: dp(1),
    };
    for (const paints of [
      { foreground: plain(fill(ink)), background: plain(fill(clear)) },
      { color: plain(ink), backgroundColor: plain(clear) },
    ]) {
      assert.deepEqual(read([[path, { ...effects, ...paints }]]), expected, path);
    }
  }
});

test("an omitted paint is inert while explicit clears remain at their own source positions", () => {
  const base = { fontSize: dp(15) };
  assert.deepEqual(read([[text, base]]), [{ style: [["fontSize", length(15)]] }]);
  assert.deepEqual(
    read([
      [
        text,
        {
          ...base,
          decorationThickness: plain(1),
          shadows: plain(null),
          backgroundColor: plain(null),
          foreground: plain(null),
          fontFamilyFallback: plain(null),
        },
      ],
    ]),
    read([[text, base]]),
  );
  assert.deepEqual(read([[leaf + "shadows", [], { unit: "dp" }]]), [
    { style: [["textShadow", { kind: "textShadows", layers: [] }]] },
  ]);
  const fact = (path: string, value: unknown, source: string) => ({
    platform: "Flutter",
    path,
    value,
    from: {
      syntax: "inline",
      text: source,
      location: { file: "a.dart", line: 1, column: 1, start: 0, end: 1 },
    },
  });
  const a = fact(
    text,
    { shadows: dp([resolved]), decoration: plain(combine("lineThrough")) },
    "set",
  );
  const middle = fact("widgets.Text.maxLines", 2, "other");
  const b = fact(text, { shadows: dp([]), decoration: plain(combine()) }, "reset");
  const [result] = convertElements([[a, middle, b]]);
  assert.deepEqual(result.unresolvedStyle, []);
  assert.deepEqual(result.style, [
    { property: "textShadow", value: { kind: "textShadows", layers: [layer(5)] }, from: a.from },
    { property: "textDecorationLine", value: word("line-through"), from: a.from },
    { property: "maxLines", value: { kind: "number", value: 2 }, from: middle.from },
    { property: "textShadow", value: { kind: "textShadows", layers: [] }, from: b.from },
    { property: "textDecorationLine", value: word("none"), from: b.from },
  ]);
});

test("the preferred font precedes local fallbacks without borrowing a sibling's family", () => {
  const list = plain(["Noto Sans", "serif"]);
  const primary = { fontFamily: plain("A") };
  const pair = { fontFamilyFallback: list, ...primary };
  assert.deepEqual(
    read([
      [text, pair],
      [text, { fontFamilyFallback: list }],
      [text, { ...primary, fontFamilyFallback: plain([]) }],
    ]),
    [
      {
        style: [
          ["fontFamily", word('A, "Noto Sans", serif')],
          ["fontFamily", word('"Noto Sans", serif')],
          ["fontFamily", word("A")],
        ],
      },
    ],
  );
  assert.deepEqual(
    read([
      [leaf + "fontFamily", "A"],
      [leaf + "fontFamilyFallback", list.value],
    ]),
    [
      {
        style: [
          ["fontFamily", word("A")],
          ["fontFamily", word('A, "Noto Sans", serif')],
        ],
      },
    ],
  );
  assert.deepEqual(
    read([
      [
        "material.TabBar.labelStyle",
        { ...pair, backgroundColor: plain(ink), shadows: dp([resolved, constructed]) },
      ],
    ]),
    [
      {
        on: "label",
        state: "selected",
        style: [
          ["background", color("#010203ff")],
          ["fontFamily", word('A, "Noto Sans", serif')],
          ["textShadow", shadows],
        ],
      },
    ],
  );
});

test("a multiplier uses the nearest metric, not a guessed size or an unrelated declaration", () => {
  const metric = "font.underlineThickness";
  const style = { fontSize: dp(20), decorationThickness: plain(2) };
  assert.deepEqual(
    read(
      [[text, style]],
      [
        [metric, 0.05],
        [metric, 0.075],
      ],
    ),
    [
      {
        style: [
          ["fontSize", length(20)],
          ["textDecorationThickness", length(3)],
        ],
      },
    ],
  );
  const invalid: Row[][] = [
    [],
    [[metric, -1]],
    [[metric, 0.05, { unit: "dp" }]],
    [[metric, 0.05, { on: "icon" }]],
  ];
  for (const around of invalid) assert.ok(read([[text, style]], around)[0].open?.length);
  assert.ok(
    read(
      [
        [leaf + "fontSize", 20, { unit: "dp" }],
        [text, { decorationThickness: plain(2) }],
      ],
      [[metric, 0.05]],
    )[0].open?.length,
  );
});

test("conflicting paints, missing measurements and broken lists leave the independent neighbor alone", () => {
  const neighbor: Row = ["widgets.Text.maxLines", 2];
  const bad: Row[] = [
    [leaf + "shadows", [resolved, shadow({ blurRadius: dp(-1) })], { unit: "dp" }],
    [leaf + "shadows", [resolved, constructed], { unit: "px" }],
    [leaf + "decoration", combine("underline", "bad")],
    [text, { shadows: dp([resolved, shadow({ blurRadius: { value: 1, unit: "px" } })]) }],
    [text, { shadows: dp([resolved, { ...resolved, blurSigma: -1 }]) }],
    [text, { shadows: plain([resolved]) }],
    [text, { shadows: dp([resolved, { ...resolved, color: [0, 0, 0, 256] }]) }],
    [text, { decoration: plain(combine("underline", "invalid")) }],
    [text, { foreground: plain(fill(ink)), color: plain(ink) }],
    [text, { background: plain(fill(clear)), backgroundColor: plain(clear) }],
    [text, { background: plain({ ...fill(ink), shader: "unsupported" }) }],
    [text, { foreground: plain({ ...fill(ink), style: plain("stroke") }) }],
    [
      text,
      { backgroundColor: plain(clear), height: plain(1.5), leadingDistribution: plain("even") },
    ],
    [text, { backgroundColor: dp(ink) }],
    [text, { fontFamily: plain("A"), fontFamilyFallback: plain(["B", 3]) }],
    [text, { fontFamily: dp("A"), fontFamilyFallback: plain(["B"]) }],
    [text, { decorationThickness: dp(-1) }],
    [text, { decorationThickness: { value: 2, unit: "px" } }],
  ];
  for (const input of bad) {
    const [result] = read([input, neighbor]);
    assert.ok(result.open?.length, JSON.stringify(input));
    assert.deepEqual(result.style, read([neighbor])[0].style, JSON.stringify(input));
  }
});
