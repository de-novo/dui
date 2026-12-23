// Writes the models of `fixtures/pictures`: one model per value of the style properties that
// have no generated cell. The comparison with Chrome reads them next to the cells; they are
// kept apart because `generate.ts` owns `fixtures/cells` and the render support table.
//   node dist/pictures.js [--check]
// --check fails when a file is missing or out of date and changes nothing.
import { createHash } from "node:crypto";
import {
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { resolve } from "node:path";
import { deflateSync } from "node:zlib";
import { adapterRoot, repoRoot, type Json } from "./cells.js";
import { baseModel, type SceneDecl, type SceneNode } from "./fixturelib.js";
import { drawingPictures } from "./drawing-pictures.js";
import { drawnPictures } from "./drawn-pictures.js";
import { boxPathPictures } from "./box-path-pictures.js";
import { painterPictures } from "./painter-pictures.js";
import { verticalPictures } from "./vertical-pictures.js";
import { lineStrutPictures } from "./line-strut-pictures.js";
import { scrollAnchorPictures } from "./scroll-anchor-pictures.js";
import { lengthSumPictures, trackSumPictures } from "./length-sum-pictures.js";
import { ratioLimitPictures } from "./ratio-limit-pictures.js";

type Style = Record<string, Json | string | number>;
type Content = string | SceneNode[] | undefined;

const files = new Map<string, string | Buffer>();
const known = new Set<string>(
  JSON.parse(
    readFileSync(
      resolve(repoRoot, "schemas/source-model.v1.schema.json"),
      "utf8",
    ),
  ).$defs.styleProperty.enum,
);

/** `12px`, `50%`, `#0080ff`, a number, a list of transforms, or else a keyword. */
function value(input: Json | string | number): Json {
  if (typeof input === "number") return { kind: "number", value: input };
  if (Array.isArray(input)) return { kind: "transforms", operations: input };
  if (typeof input === "object") return input;
  if (/^#[0-9a-f]{6}([0-9a-f]{2})?$/.test(input))
    return { kind: "color", value: input };
  const length = input.match(/^(-?[\d.]+)(%|[a-z]+)$/);
  if (length)
    return {
      kind: "length",
      value: Number(length[1]),
      unit: length[2] === "%" ? "percent" : length[2],
    };
  return { kind: "keyword", value: input };
}

const px = (amount: number): Json => ({ value: amount, unit: "px" });
const turn = (x: number, y: number, degrees: number): Json => ({
  rotate3d: { x, y, z: 0, degrees },
});

const sides = (name: string, [top, end, bottom, start]: number[]): Style => ({
  [`${name}Top`]: `${top}px`,
  [`${name}End`]: `${end}px`,
  [`${name}Bottom`]: `${bottom}px`,
  [`${name}Start`]: `${start}px`,
});

/** The box that Chrome's own style sheet gives a control, as extraction writes it. */
function controlStyle(tag: string, type: string): Style {
  const line = {
    borderWidth: "2px",
    borderStyle: "inset",
    borderColor: "#767676",
  };
  if (tag === "button")
    return {
      ...line,
      borderStyle: "outset",
      ...sides("padding", [1, 6, 1, 6]),
      boxSizing: "border-box",
      textAlign: "center",
    };
  if (tag === "progress")
    return { boxSizing: "border-box", verticalAlign: "-0.2em" };
  if (tag !== "input") return {};
  if (type === "checkbox")
    return { ...sides("margin", [3, 3, 3, 4]), boxSizing: "border-box" };
  if (type === "radio")
    return { ...sides("margin", [3, 3, 0, 5]), boxSizing: "border-box" };
  if (type === "range") return sides("margin", [2, 2, 2, 2]);
  return { ...line, ...sides("padding", [1, 2, 1, 2]), background: "#ffffff" };
}

function el(
  tag: string,
  style: Style = {},
  content?: Content,
  props?: Json,
): SceneNode {
  for (const property of Object.keys(style))
    if (!known.has(property))
      throw new Error(`the model has no property ${property}`);
  // Extraction writes the display of a control, which is not the initial one.
  if (["input", "button", "progress"].includes(tag))
    style = { display: "inline-block", ...style };
  const own = controlStyle(tag, String(props?.type ?? "text"));
  return {
    id: "",
    tag,
    ...(props ? { props } : {}),
    style: [
      ...Object.entries(own).map(([property, input]): SceneDecl => ({
        property,
        value: value(input),
        userAgent: true,
      })),
      ...Object.entries(style).map(([property, input]) => ({
        property,
        value: value(input),
      })),
    ],
    ...(typeof content === "string"
      ? { text: content }
      : { children: content ?? [] }),
  };
}

const div = (style: Style = {}, content?: Content, props?: Json) =>
  el("div", style, content, props);
const span = (style: Style = {}, content?: Content) =>
  el("span", style, content);
/** Text between inline elements. */
const run = (text: string) => el("span", {}, text);
const svg = (children: SceneNode[], props: Json = {}) =>
  el("svg", { display: "block", width: "200px", height: "140px" }, children, {
    width: "200",
    height: "140",
    ...props,
  });

/** Generated boxes are named after their element and pseudo-element, their content below. */
const PSEUDO: Record<string, string> = {
  before: "before",
  after: "after",
  firstLetter: "first-letter",
  firstLine: "first-line",
};

function number(node: SceneNode, id: string): void {
  node.id = id;
  node.children?.forEach((child, index) => number(child, `${id}.${index}`));
  for (const [side, box] of Object.entries(node.generatedBoxes ?? {})) {
    box.id = `${id}::${PSEUDO[side]}`;
    box.children?.forEach((child, index) =>
      number(child, `${box.id}/${index}`),
    );
  }
}

/** One model. The page is 240x160 with 20px text, so that every scene fits. */
function picture(
  property: string,
  name: string,
  children: SceneNode[],
  root: Style = {},
  state: Json = {},
): void {
  const scene = div(
    {
      width: "240px",
      height: "160px",
      background: "#ffffff",
      fontSize: "20px",
      color: "#111111",
      position: "relative",
      ...root,
    },
    children,
  );
  number(scene, "root");
  const file = `style.${property}--${name.replaceAll(" ", "-").replaceAll('"', "")}.json`;
  if (files.has(file)) throw new Error(`two pictures are called ${file}`);
  files.set(
    file,
    `${JSON.stringify({ ...baseModel(scene), ...state }, null, 1)}\n`,
  );
}

/** `node` with a `::selection` style: declarations whose condition is the highlight. */
function selectionStyle(node: SceneNode, style: Style): SceneNode {
  for (const property of Object.keys(style))
    if (!known.has(property))
      throw new Error(`the model has no property ${property}`);
  node.style = [
    ...(node.style ?? []),
    ...Object.entries(style).map(([property, input]) => ({
      property,
      value: value(input),
      when: { highlight: "selection" },
    })),
  ];
  return node;
}

/** The selected-text state from byte `start` of text node `from` to byte `end` of `to`. */
const selecting = (
  from: string,
  start: number,
  to: string,
  end: number,
): Json => ({
  textSelection: {
    start: { node: from, offset: start },
    end: { node: to, offset: end },
  },
});

/** The same scene once for each value, and once with the last value coming from the parent. */
function pictures(
  property: string,
  values: (string | number | [name: string, value: Json | string | number])[],
  scene: (style: Style) => SceneNode[],
  inherit = true,
): void {
  const named = values.map((entry): [string, Json | string | number] =>
    Array.isArray(entry) ? entry : [String(entry), entry],
  );
  for (const [name, entry] of named)
    picture(property, name, scene({ [property]: entry }));
  const last = named.at(-1);
  if (inherit && last)
    picture(property, "inherit", [
      div({ [property]: last[1] }, scene({ [property]: "inherit" })),
    ]);
}

/** An opaque RGB picture as PNG bytes, stored without compression so that they never change.
 * `exif` is the `Orientation` tag (0x0112) of its Exif data. */
function png(
  width: number,
  height: number,
  pixel: (x: number, y: number) => number[],
  exif?: number,
): Buffer {
  const rows: number[] = [];
  for (let y = 0; y < height; y += 1) {
    rows.push(0);
    for (let x = 0; x < width; x += 1) rows.push(...pixel(x, y));
  }
  const crc = (bytes: Buffer): number => {
    let sum = ~0;
    for (const byte of bytes) {
      sum ^= byte;
      for (let bit = 0; bit < 8; bit += 1)
        sum = (sum >>> 1) ^ (sum & 1 ? 0xedb88320 : 0);
    }
    return ~sum >>> 0;
  };
  const chunk = (type: string, data: Buffer): Buffer => {
    const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc(body), body.length + 4);
    return out;
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    // A big-endian TIFF header and one directory with one entry.
    ...(exif
      ? [
          chunk(
            "eXIf",
            Buffer.from(
              `4d4d002a0000000800010112000300000001000${exif}000000000000`,
              "hex",
            ),
          ),
        ]
      : []),
    chunk("IDAT", deflateSync(Buffer.from(rows), { level: 0 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const checker = png(5, 4, (x, y) =>
  (x + y) % 2 ? [255, 160, 0] : [0, 40, 160],
);
const checkerHash = createHash("sha256").update(checker).digest("hex");
const CHECKER = `asset-${checkerHash}.png`;
files.set(CHECKER, checker);
const checkerPaint = {
  kind: "image",
  reference: {
    kind: "asset",
    asset: CHECKER,
    sha256: checkerHash,
    bytes: checker.length,
  },
};
const gradient = (angle: number, ...colors: string[]): Json => ({
  kind: "linearGradient",
  angle,
  stops: colors.map((color) => ({ color })),
});
const fill = (...paints: Json[]): Json => ({
  kind: "fillLayers",
  layers: paints.map((paint) => ({ paint })),
});

// A 20x10 red SVG drawing, for images the painter must draw as vectors.
const redSvg = Buffer.from(
  '<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="#ff0000"/></svg>',
);
const redSvgHash = createHash("sha256").update(redSvg).digest("hex");
const RED_SVG = `asset-${redSvgHash}.svg`;
files.set(RED_SVG, redSvg);
const redSvgPaint = {
  kind: "image",
  reference: {
    kind: "asset",
    asset: RED_SVG,
    sha256: redSvgHash,
    bytes: redSvg.length,
  },
};

// ---- Text ------------------------------------------------------------------------------

{
  type Shadow = [x: Json, y: Json, blur: Json, color?: string];
  const shadows = (...layers: Shadow[]): Json => ({
    kind: "textShadows",
    layers: layers.map(([x, y, blur, color]) => ({
      x,
      y,
      blur,
      ...(color ? { color } : {}),
    })),
  });
  const em = (amount: number): Json => ({ value: amount, unit: "em" });
  const text = (style: Style) => [
    div(
      {
        fontSize: "36px",
        lineHeight: "48px",
        color: "#0000aa",
        paddingStart: "20px",
        ...style,
      },
      "Ag jy",
    ),
  ];
  pictures(
    "textShadow",
    [
      ["offset", shadows([px(3), px(3), px(0), "#ff0000"])],
      ["negative", shadows([px(-3), px(-2), px(0), "#00aa00"])],
      ["current-color", shadows([px(4), px(4), px(0)])],
      ["blur", shadows([px(4), px(4), px(4), "#000000"])],
      [
        "of-two-units",
        shadows([
          { sum: [em(0.1), px(2)] },
          { sum: [em(0.25), px(-2)] },
          px(0),
        ]),
      ],
      ["wide-blur", shadows([px(0), px(0), px(16), "#ff0000"])],
      ["alpha", shadows([px(4), px(4), px(0), "#ff000080"])],
      ["em", shadows([em(0.15), em(0.1), em(0.05), "#ff0000"])],
      // The first layer is behind the second one.
      [
        "layers",
        shadows(
          [px(6), px(6), px(0), "#ff0000"],
          [px(3), px(3), px(0), "#00cc00"],
        ),
      ],
    ],
    text,
  );
  const red = shadows([px(3), px(3), px(0), "#ff0000"]);
  picture("textShadow", "none", [
    div({ textShadow: red }, text({ textShadow: shadows() })),
  ]);
  // CSS Text Decoration 3 §4: a shadow is also cast by the lines of the text.
  picture(
    "textShadow",
    "decoration",
    text({
      textShadow: red,
      textDecorationLine: "underline",
      textDecorationColor: "#0000aa",
    }),
  );
  picture("textShadow", "inline", [
    div({ fontSize: "28px", lineHeight: "40px" }, [
      run("One "),
      span({ textShadow: red }, "two"),
      run(" six"),
    ]),
  ]);
}

pictures(
  "wordSpacing",
  [
    "normal",
    "12px",
    "-4px",
    "0.5em",
    "1rem",
    "1ch",
    "1ex",
    "3vw",
    [
      "clamp",
      {
        kind: "clamp",
        min: px(4),
        preferred: { value: 5, unit: "vw" },
        max: px(16),
      },
    ],
  ],
  (style) => [
    div({ background: "#eeeeee", ...style }, "a bc def gh"),
    div({ background: "#ddddff", ...style, textAlign: "end" }, "a bc def gh"),
    div({ background: "#eeeeee", ...style, whiteSpace: "pre" }, "a  b\u00a0c"),
    div({ background: "#ddddff", ...style, width: "110px" }, "one two three"),
  ],
);
// The computed length is inherited, not the em value.
picture("wordSpacing", "inherited-em", [
  div({ fontSize: "32px", lineHeight: "40px", wordSpacing: "0.5em" }, [
    div({ fontSize: "16px" }, "a bc def"),
  ]),
]);

pictures(
  "bidiMode",
  [
    "normal",
    "embed",
    "isolate",
    "bidi-override",
    "isolate-override",
    "plaintext",
  ],
  (style) => [
    div({}, [
      run("1 car "),
      span(
        { writingDirection: "rtl", ...style, background: "#ddddff" },
        "אבג 12 def",
      ),
      run(" 34 end"),
    ]),
    div({}, [
      run("אב "),
      span(
        { writingDirection: "ltr", ...style, background: "#ddddff" },
        "abc! אבג",
      ),
      run(" 5 גד"),
    ]),
    div(
      { writingDirection: "ltr", ...style, background: "#eeeeee" },
      "אבג def!",
    ),
    div(
      { writingDirection: "rtl", ...style, background: "#ddddff" },
      "abc אבג!",
    ),
  ],
  false,
);

{
  const text = (style: Style) => [
    div(
      {
        width: "104px",
        background: "#eeeeee",
        contentLanguage: '"en"',
        ...style,
      },
      "extra\u00adordinary docu\u00admentation",
      { lang: "en" },
    ),
  ];
  pictures("hyphenation", ["none", "manual", "auto"], text);
  picture("hyphenation", "auto-words", [
    div(
      {
        width: "104px",
        background: "#eeeeee",
        contentLanguage: '"en"',
        hyphenation: "auto",
      },
      "incomprehensible representation",
      { lang: "en" },
    ),
  ]);
  pictures("hyphenationCharacter", ["auto", '"="', '"~~"'], text);
  // "incomprehensible" has 16 letters and "representation" 14.
  pictures(
    "hyphenationLimits",
    ["auto", "15 auto auto", "auto 6 auto", "auto auto 6"],
    (style) => [
      div(
        {
          width: "104px",
          background: "#eeeeee",
          contentLanguage: '"en"',
          hyphenation: "auto",
          ...style,
        },
        "incomprehensible representation",
        { lang: "en" },
      ),
    ],
  );
}

pictures(
  "lineBreakStrictness",
  ["auto", "loose", "normal", "strict", "anywhere"],
  (style) => [
    div(
      {
        display: "flex",
        fontFamily: "Hiragino Sans",
        contentLanguage: '"ja"',
        columnGap: "4px",
        width: "254px",
      },
      ["ああああーあ", "ああああ々あ", "ああああ、あ"].map((text) =>
        div(
          {
            width: "82px",
            height: "80px",
            shrink: 0,
            background: "#eeeeee",
            ...style,
          },
          text,
          {
            lang: "ja",
          },
        ),
      ),
    ),
    div({ width: "82px", background: "#ddddff", ...style }, "abcdefghijkl"),
  ],
);

pictures("textSizeAdjust", ["auto", "none", 1.5, 0.5], (style) => [
  div({ background: "#eeeeee", ...style }, "Ag Moon"),
  div({ background: "#ddddff", width: "120px", ...style }, "two lines of text"),
]);

pictures(
  "textAlignLast",
  ["auto", "start", "end", "left", "right", "center", "justify"],
  (style) => [
    div(
      { width: "150px", background: "#eeeeee", ...style },
      "some text on two lines",
    ),
    div(
      { width: "150px", background: "#ddddff", textAlign: "justify", ...style },
      "some text on two lines",
    ),
    div(
      {
        width: "150px",
        background: "#eeeeee",
        writingDirection: "rtl",
        ...style,
      },
      "last",
    ),
  ],
);

pictures(
  "textJustify",
  ["auto", "none", "inter-word", "inter-character"],
  (style) => [
    div(
      { width: "150px", background: "#eeeeee", textAlign: "justify", ...style },
      "some text which fills three lines",
    ),
    div(
      {
        width: "150px",
        background: "#ddddff",
        textAlign: "justify",
        textAlignLast: "justify",
        ...style,
      },
      "a bc",
    ),
  ],
);

pictures(
  "textBoxTrim",
  ["none", "start", "end", "both"],
  (style) => [
    div({ lineHeight: "44px", background: "#ddddff", ...style }, "Agx jy"),
    div(
      { width: "80px", lineHeight: "30px", background: "#ffdddd", ...style },
      "Agx jy two",
    ),
  ],
  false,
);
pictures(
  "textBoxEdge",
  [
    "auto",
    "text text",
    "cap alphabetic",
    "ex alphabetic",
    "cap text",
    "ex text",
    "text alphabetic",
  ],
  (style) => [
    div(
      {
        lineHeight: "44px",
        background: "#ddddff",
        textBoxTrim: "both",
        ...style,
      },
      "Agx jy",
    ),
    div(
      {
        lineHeight: "44px",
        background: "#ffdddd",
        textBoxTrim: "start",
        ...style,
      },
      "Agx jy",
    ),
  ],
);

{
  const text = (style: Style) => [
    div(
      { fontSize: "28px", lineHeight: "56px", background: "#eeeeee", ...style },
      "Agj xy z",
    ),
  ];
  const shapes = ["dot", "circle", "double-circle", "triangle", "sesame"];
  pictures(
    "textEmphasisMark",
    [
      "none",
      ...shapes.map((shape) => `open ${shape}`),
      ...shapes.map((shape) => `filled ${shape}`),
      '"x"',
    ],
    text,
  );
  const dots = { textEmphasisMark: "filled dot" };
  pictures(
    "textEmphasisColor",
    ["currentcolor", "#ff0000", "#0000ff80"],
    (style) => text({ ...dots, ...style }),
  );
  pictures(
    "textEmphasisPosition",
    ["over right", "over left", "under left", "under right"],
    (style) => text({ ...dots, ...style }),
  );
}

{
  const lines = (style: Style) => [
    div(
      { fontFamily: "Hiragino Sans", background: "#eeeeee", ...style },
      "国abc国12国%国",
    ),
    div(
      { fontFamily: "Hiragino Sans", background: "#ddddff", ...style },
      "あa(国)あ 1あ",
    ),
  ];
  pictures("textAutospace", ["normal", "no-autospace"], lines);
  pictures(
    "textSpacingTrim",
    ["normal", "space-all", "space-first", "trim-start"],
    (style) => [
      div(
        { fontFamily: "Hiragino Sans", background: "#eeeeee", ...style },
        "「国」「国」、（国）",
      ),
      div(
        {
          fontFamily: "Hiragino Sans",
          background: "#ddddff",
          width: "84px",
          ...style,
        },
        "国国国国「国」国",
      ),
    ],
  );
}

{
  // Lines run along the inline axis and stack along the block axis, which the writing mode
  // turns (CSS Writing Modes 4 §3.1). The padding and the width of the second block show
  // which physical sides and axis each takes.
  const flow = (style: Style) => [
    div({ height: "120px", background: "#eeeeee", ...style }, [
      div(
        { background: "#ddddff", paddingTop: "6px", paddingStart: "10px" },
        "Ab cd ef gh",
      ),
      div({ background: "#ffdddd", width: "30px" }, "xy"),
    ]),
  ];
  pictures(
    "writingMode",
    [
      "horizontal-tb",
      "vertical-rl",
      "vertical-lr",
      "sideways-rl",
      "sideways-lr",
    ],
    flow,
  );
  // Upright ideographs and sideways letters in one vertical line (`text-orientation: mixed`).
  for (const mode of ["vertical-rl", "vertical-lr"])
    picture("writingMode", `${mode}-mixed`, [
      div(
        {
          fontFamily: "Hiragino Sans",
          height: "140px",
          background: "#ddddff",
          writingMode: mode,
        },
        "国a国bc 12あ",
      ),
    ]);
  // A vertical line of several font sizes and families aligns them on the central
  // baseline (CSS Writing Modes 4 §4.2), not on the alphabetic one.
  for (const mode of ["vertical-rl", "vertical-lr"])
    picture("writingMode", `${mode}-font-sizes`, [
      div({ height: "160px", background: "#ddddff", writingMode: mode }, [
        run("Ab"),
        span({ fontSize: "32px", background: "#ffdddd" }, "Cd"),
        run("ef"),
        span({ fontFamily: "Hiragino Sans", fontSize: "24px" }, "国"),
      ]),
    ]);
  // Atomic boxes in a vertical line: their middle is their central baseline (CSS Inline 3
  // §4.2), on the line's central baseline.
  for (const mode of ["vertical-rl", "vertical-lr"])
    picture("writingMode", `${mode}-atomic`, [
      div({ height: "160px", background: "#ddddff", writingMode: mode }, [
        run("Ab"),
        el("img", { width: "20px", height: "12px" }, [], {
          src: CHECKER,
          assetSrc: CHECKER,
          alt: "",
          intrinsicWidth: 5,
          intrinsicHeight: 4,
        }),
        run("cd"),
        span({
          display: "inline-block",
          width: "30px",
          height: "14px",
          background: "#88cc88",
        }),
        run("ef"),
      ]),
    ]);
  // How the glyphs of a vertical line stand (CSS Writing Modes 4 §5.1): an upright cell
  // advances by the font's vertical advance, a sideways run by its horizontal advances.
  pictures(
    "verticalGlyphOrientation",
    ["mixed", "upright", "sideways"],
    (style) => [
      div(
        {
          height: "160px",
          background: "#eeeeee",
          writingMode: "vertical-rl",
          ...style,
        },
        [
          div({ background: "#ddddff" }, "Ab 国x"),
          div(
            { fontFamily: "Hiragino Sans", background: "#ffdddd" },
            "国a12あ",
          ),
        ],
      ),
    ],
  );
  // Line rules of drafts Chrome does not implement: it places and breaks the lines as if
  // they were not set, and so does dui, which reports them.
  const paragraph = (style: Style) => [
    div(
      { width: "150px", background: "#eeeeee", ...style },
      "\u201cQuoted text, on two lines.\u201d",
    ),
  ];
  pictures(
    "hangingPunctuation",
    ["none", "first", "last", "first allow-end last", "force-end"],
    paragraph,
  );
  pictures("lineGridSnap", ["none", "baseline", "contain"], paragraph);
  pictures("avoidLineBreakInside", ["auto", "avoid"], (style) => [
    div({ width: "150px", background: "#eeeeee" }, [
      run("Text before "),
      span({ background: "#ddddff", ...style }, "an inline box"),
      run(" and after."),
    ]),
  ]);
  // Characters squeezed into one upright cell (§8.1).
  pictures("combinedUprightText", ["none", "all"], (style) => [
    div(
      {
        fontFamily: "Hiragino Sans",
        height: "140px",
        background: "#ddddff",
        writingMode: "vertical-rl",
      },
      [run("国"), span(style, "12"), run("国"), span(style, "123"), run("国")],
    ),
  ]);
}

{
  // Native text rules. The web renderer writes each as the plain CSS that draws it by the
  // platform's documented definition (src/native-text.ts).
  const lines = (style: Style, extra: Style = {}) => [
    div(
      { width: "150px", background: "#ddddff", ...extra, ...style },
      "Two lines of some text",
    ),
  ];
  pictures(
    "firstBaselineOffset",
    ["none", "10px", "40px"],
    (style) => lines(style),
    false,
  );
  pictures(
    "lastBaselineOffset",
    ["none", "10px", "40px"],
    (style) => lines(style),
    false,
  );
  pictures("minLines", [0, 1, 4], (style) => lines(style), false);
  pictures("minLineBoxHeight", ["none", "10px", "40px"], (style) =>
    lines(style, { lineHeight: "24px" }),
  );
  pictures("maxLineBoxHeight", ["none", "16px", "40px"], (style) =>
    lines(style, { lineHeight: "30px" }),
  );
  pictures("leadingDistribution", [0.5, 0, 1, "proportional"], (style) =>
    lines(style, { lineHeight: "48px" }),
  );
  pictures("paragraphSpacing", ["0px", "12px"], (style) => [
    div(
      {
        width: "200px",
        background: "#ddddff",
        whiteSpace: "pre-line",
        ...style,
      },
      "First\nSecond para\nThird",
    ),
  ]);
  const word = (style: Style) => [
    div({ background: "#ddddff", ...style }, "Glyph Ag"),
  ];
  pictures("glyphScaleX", [1, 1.5, 0.6], word);
  pictures("glyphSkewX", [0, 0.25, -0.25], word);
  const struck = (style: Style) => [
    div(
      {
        fontSize: "30px",
        textDecorationLine: "underline line-through",
        textDecorationColor: "#0000ff",
        ...style,
      },
      "Struck",
    ),
  ];
  pictures("lineThroughColor", ["auto", "#ff0000"], struck, false);
  pictures(
    "lineThroughStyle",
    ["auto", "solid", "double", "dotted", "dashed", "wavy"],
    struck,
    false,
  );
  pictures("textWidthBasis", ["available", "longest-line"], (style) => [
    div(
      { background: "#ddddff", whiteSpace: "pre-line", ...style },
      "Ab\nA longer line",
    ),
  ]);
}

{
  // Android `View.hasOverlappingRendering()`: a group fades the element as one image, so
  // the overlap of its children shows the front one only; per draw fades every step, so the
  // back child shows through the front one.
  pictures(
    "opacityCompositing",
    ["group", "per-draw"],
    (style) => [
      div(
        {
          position: "relative",
          width: "160px",
          height: "90px",
          opacity: 0.5,
          ...style,
        },
        [
          div({
            position: "absolute",
            left: "0px",
            top: "0px",
            width: "100px",
            height: "60px",
            background: "#ff0000",
          }),
          div(
            {
              position: "absolute",
              left: "50px",
              top: "30px",
              width: "100px",
              height: "60px",
              background: "#0000ff",
              color: "#ffffff",
            },
            "Ag",
          ),
        ],
      ),
    ],
    false,
  );
  // Flutter `FittedBox`: the one child is scaled into the box by `applyBoxFit`, centred.
  const fitted = (style: Style, width: string, height: string) =>
    div({ width: "70px", height: "70px", background: "#e0e0e0", ...style }, [
      div({ width, height, background: "#4080ff", color: "#ffffff" }, [
        span({}, "Fit"),
      ]),
    ]);
  pictures(
    "subtreeFit",
    [
      "normal",
      "fill",
      "contain",
      "cover",
      "fit-width",
      "fit-height",
      "none",
      "scale-down",
    ],
    (style) => [
      div({ display: "flex", columnGap: "10px" }, [
        fitted(style, "112px", "56px"),
        fitted(style, "28px", "21px"),
        fitted(style, "21px", "42px"),
      ]),
    ],
    false,
  );
  // Android `View` fading edges: the content fades toward the edges it can scroll past.
  const stripes = (count: number) =>
    Array.from({ length: count }, (_, index) =>
      div({
        height: "20px",
        background: index % 2 === 0 ? "#ff8000" : "#0060ff",
      }),
    );
  const scroller = (style: Style) =>
    div({ display: "flex", columnGap: "10px", background: "#ffffff" }, [
      div(
        {
          width: "120px",
          height: "100px",
          overflowX: "hidden",
          overflowY: "hidden",
          ...style,
        },
        stripes(8),
      ),
      div(
        {
          width: "80px",
          height: "60px",
          overflowX: "hidden",
          overflowY: "hidden",
          ...style,
        },
        [
          div(
            { width: "200px", height: "60px", background: "#00a060" },
            "Wide row",
          ),
        ],
      ),
    ]);
  pictures(
    "scrollEdgeEffect",
    ["none", "soft", "hard"],
    (style) => [scroller(style)],
    false,
  );
  pictures(
    "scrollEdgeEffectLength",
    ["auto", "30px", "0px"],
    (style) => [scroller({ scrollEdgeEffect: "soft", ...style })],
    false,
  );
  // Android `Drawable.isAutoMirrored()`: image content mirrors in a right-to-left element.
  const quarters = png(20, 10, (x, y) =>
    x < 10
      ? y < 5
        ? [220, 0, 0]
        : [0, 160, 0]
      : y < 5
        ? [0, 0, 220]
        : [240, 180, 0],
  );
  const asset = `asset-${createHash("sha256").update(quarters).digest("hex")}.png`;
  files.set(asset, quarters);
  const image = (style: Style) =>
    el(
      "img",
      { display: "block", width: "80px", height: "40px", ...style },
      [],
      {
        src: asset,
        assetSrc: asset,
        alt: "",
        intrinsicWidth: 20,
        intrinsicHeight: 10,
      },
    );
  pictures(
    "contentMirroring",
    ["none", "rtl"],
    (style) => [div({ writingDirection: "rtl" }, [image(style)]), image(style)],
    false,
  );
  // Material `BottomAppBar` cradle, Flutter `BottomAppBar.notchMargin`: a round notch with
  // tangent fillets in one edge of the box (src/edge-cutout.ts).
  const notched = (style: Style, children: SceneNode[] = []) => [
    div(
      {
        marginTop: "20px",
        marginStart: "20px",
        width: "160px",
        height: "100px",
        background: "#2050d0",
        edgeCutoutEdge: "top",
        edgeCutoutRadius: "20px",
        edgeCutoutMargin: "4px",
        edgeCutoutFilletRadius: "8px",
        ...style,
      },
      children,
    ),
  ];
  pictures(
    "edgeCutoutEdge",
    ["none", "top", "right", "bottom", "left"],
    notched,
    false,
  );
  picture(
    "edgeCutoutEdge",
    "bordered",
    notched({
      borderWidth: "4px",
      borderStyle: "solid",
      borderColor: "#c02000",
    }),
  );
  picture("edgeCutoutEdge", "rounded", notched({ borderRadius: "30px" }));
  picture("edgeCutoutEdge", "wider", notched({ edgeCutoutMargin: "70px" }));
  picture(
    "edgeCutoutEdge",
    "shadow",
    notched({ boxShadow: "0px 4px 8px 0px #00000080" }),
  );
  picture(
    "edgeCutoutEdge",
    "clipped",
    notched({ overflowX: "hidden", overflowY: "hidden" }, [
      div({ height: "40px", background: "#f0a000" }),
    ]),
  );
  pictures("edgeCutoutCenter", ["50%", "30%", "40px"], notched, false);
  pictures("edgeCutoutRadius", ["0px", "12px", "30px"], notched, false);
  pictures("edgeCutoutMargin", ["0px", "10px"], notched, false);
  pictures(
    "edgeCutoutFilletRadius",
    ["0px", "8px", "60px"],
    (style) => notched({ edgeCutoutCenter: "50px", ...style }),
    false,
  );
  pictures(
    "edgeCutoutOffset",
    ["0px", "12px", "-10px", "30px"],
    notched,
    false,
  );
}

{
  // A family with one face only, so that bold and italic have to be made up.
  const face = {
    fontFamily: "Arial Unicode MS",
    fontSize: "30px",
    lineHeight: "44px",
  };
  pictures("fontSynthesisWeight", ["auto", "none"], (style) => [
    div({ ...face, fontWeight: 700, ...style }, "Ag Moon"),
    div({ ...face, fontWeight: 400, ...style }, "Ag Moon"),
  ]);
  pictures("fontSynthesisStyle", ["auto", "none"], (style) => [
    div({ ...face, fontStyle: "italic", ...style }, "Ag Moon"),
    div({ ...face, fontStyle: "normal", ...style }, "Ag Moon"),
  ]);
}

for (const [property, fit, limit] of [
  ["textFitMaximumSize", "grow", "150%"],
  ["textFitMinimumSize", "shrink", "80%"],
] as const)
  picture(property, limit, [
    div(
      {
        width: "200px",
        background: "#eeeeee",
        textFit: fit,
        [property]: limit,
      },
      "short",
    ),
    div(
      {
        width: "80px",
        background: "#ddddff",
        whiteSpace: "nowrap",
        textFit: fit,
        [property]: limit,
      },
      "a longer line",
    ),
  ]);
picture("textFit", "mixed content", [
  div(
    { width: "200px", background: "#eeeeee", textFit: "grow", lineHeight: 1.2 },
    [
      run("ab "),
      span(
        {
          background: "#ffcc00",
          ...sides("padding", [3, 3, 3, 3]),
          verticalAlign: "super",
        },
        "cd",
      ),
      span({ textDecorationLine: "underline", fontSize: "12px" }, " ef"),
    ],
  ),
  div(
    {
      width: "160px",
      background: "#ddddff",
      textFit: "shrink per-line-all",
      whiteSpace: "pre",
    },
    "a first line that is long\nshort\nthe second long line",
  ),
]);
pictures("textFit", ["none", "grow", "shrink", "grow per-line"], (style) => [
  div({ width: "200px", background: "#eeeeee", ...style }, "short"),
  div(
    { width: "100px", background: "#ddddff", whiteSpace: "nowrap", ...style },
    "a longer line",
  ),
]);

{
  const ruby = (style: Style) => [
    div({ fontFamily: "Hiragino Sans", fontSize: "28px", lineHeight: "60px" }, [
      run("あ"),
      el("ruby", { background: "#ddddff", ...style }, [
        run("国"),
        el("rt", { fontSize: "14px" }, "ながいよみ"),
      ]),
      run("あ"),
      el("ruby", { background: "#ffdddd", ...style }, [
        run("国語文字"),
        el("rt", { fontSize: "14px" }, "ごぶ"),
      ]),
    ]),
  ];
  pictures("rubyPosition", ["over", "under"], ruby);
  pictures(
    "rubyAlign",
    ["start", "center", "space-between", "space-around"],
    ruby,
  );
  pictures("rubyOverhang", ["none", "spaces", "auto"], ruby);
}

pictures(
  "baselineSource",
  ["auto", "first", "last"],
  (style) => [
    div({ background: "#eeeeee" }, [
      run("A "),
      el(
        "span",
        {
          display: "inline-block",
          width: "50px",
          background: "#ddddff",
          ...style,
        },
        "one two",
      ),
      run(" B "),
      el(
        "span",
        {
          display: "inline-flex",
          width: "50px",
          background: "#ffdddd",
          ...style,
        },
        [div({}, "one two")],
      ),
    ]),
  ],
  false,
);

// ---- Boxes -----------------------------------------------------------------------------

pictures(
  "containment",
  [
    "none",
    "size",
    "inline-size",
    "layout",
    "style",
    "paint",
    "size layout",
    "layout style paint",
    "size layout style paint",
  ],
  (style) => [
    div(
      {
        width: "110px",
        borderWidth: "2px",
        borderStyle: "solid",
        background: "#ddddff",
        ...style,
      },
      [
        div({
          width: "140px",
          height: "30px",
          marginTop: "12px",
          background: "#8888cc",
        }),
        div({
          position: "absolute",
          top: "0px",
          right: "0px",
          width: "14px",
          height: "14px",
          background: "#ff0000",
        }),
      ],
    ),
    div({ width: "40px", height: "10px", background: "#00aa00" }),
    div(
      {
        display: "inline-block",
        borderWidth: "1px",
        borderStyle: "solid",
        ...style,
      },
      "Ag",
    ),
  ],
  false,
);
for (const [property, side] of [
  ["containedIntrinsicWidth", "width"],
  ["containedIntrinsicHeight", "height"],
])
  pictures(
    property,
    ["none", "40px", "3em", "1.5rem"],
    (style) => [
      div(
        {
          display: "inline-block",
          [`min${side === "width" ? "Height" : "Width"}`]: "50px",
          containment: "size",
          borderWidth: "2px",
          borderStyle: "solid",
          background: "#ddddff",
          ...style,
        },
        "Ag Moon",
      ),
    ],
    false,
  );
pictures(
  "contentVisibility",
  ["visible", "auto", "hidden"],
  (style) => [
    div(
      {
        width: "120px",
        borderWidth: "2px",
        borderStyle: "solid",
        background: "#ddddff",
        ...style,
      },
      [
        div({ width: "160px", height: "20px", background: "#8888cc" }),
        div({}, "Ag Moon"),
      ],
    ),
    div({ width: "60px", height: "10px", background: "#00aa00" }),
    div(
      {
        width: "80px",
        containedIntrinsicHeight: "24px",
        background: "#ffdddd",
        ...style,
      },
      "two lines here",
    ),
  ],
  false,
);

{
  const box = {
    width: "120px",
    height: "50px",
    borderWidth: "1px",
    borderStyle: "solid",
    background: "#eeeeee",
  };
  pictures(
    "resizeHandle",
    ["none", "both", "horizontal", "vertical"],
    (style) => [
      div({ ...box, overflowX: "hidden", overflowY: "hidden", ...style }, "Ag"),
    ],
    false,
  );
  // CSS Basic User Interface 4 §5.1: only a scroll container can be resized.
  picture("resizeHandle", "both-visible-overflow", [
    div({ ...box, resizeHandle: "both" }, "Ag"),
  ]);
  picture("resizeHandle", "both-auto-overflow", [
    div(
      { ...box, overflowX: "auto", overflowY: "auto", resizeHandle: "both" },
      "Ag",
    ),
  ]);
  picture("resizeHandle", "both-rtl", [
    div(
      {
        ...box,
        overflowX: "hidden",
        overflowY: "hidden",
        writingDirection: "rtl",
        resizeHandle: "both",
      },
      "Ag",
    ),
  ]);
}

{
  const words = (style: Style, extra: Style = {}) => [
    div({ width: "120px", lineHeight: "36px", paddingStart: "8px" }, [
      span(
        {
          background: "#ffdd88",
          borderWidth: "3px",
          borderStyle: "solid",
          borderColor: "#aa0000",
          borderRadius: "8px",
          paddingStart: "8px",
          paddingEnd: "8px",
          ...extra,
          ...style,
        },
        "one two three four",
      ),
    ]),
  ];
  pictures(
    "boxDecorationBreak",
    ["slice", "clone"],
    (style) => words(style),
    false,
  );
  for (const name of ["slice", "clone"]) {
    picture(
      "boxDecorationBreak",
      `${name}-gradient`,
      words(
        { boxDecorationBreak: name },
        { fillLayers: fill(gradient(90, "#ff8888", "#8888ff")) },
      ),
    );
    picture(
      "boxDecorationBreak",
      `${name}-shadow`,
      words(
        { boxDecorationBreak: name },
        { shadowX: "4px", shadowY: "4px", shadowColor: "#00000080" },
      ),
    );
  }
}

{
  const cell = {
    borderWidth: "2px",
    borderStyle: "solid",
    borderColor: "#0000aa",
    background: "#ddddff",
    width: "50px",
    height: "24px",
  };
  pictures("emptyCells", ["show", "hide"], (style) => [
    el("table", { borderCollapse: "separate", ...style }, [
      el("tbody", {}, [
        el("tr", {}, [el("td", cell, "A"), el("td", cell)]),
        el("tr", {}, [el("td", cell), el("td", cell, "B")]),
      ]),
    ]),
  ]);
}

for (const corner of ["TopLeft", "TopRight", "BottomRight", "BottomLeft"])
  pictures(
    `corner${corner}Shape`,
    ["square", "notch", 1, 2, 0, -1, 0.5, 5],
    (style) => [
      div({
        width: "120px",
        height: "80px",
        borderWidth: "4px",
        borderStyle: "solid",
        borderColor: "#aa0000",
        background: "#ddddff",
        borderRadius: "30px",
        ...style,
      }),
    ],
    false,
  );

{
  // A corner whose vertical radius is not its horizontal one (CSS Backgrounds 3 §4.1).
  const corners = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"];
  const box = (style: Style, children?: Content) => [
    div(
      {
        position: "absolute",
        left: "50px",
        top: "30px",
        width: "120px",
        height: "80px",
        background: "#ddddff",
        ...style,
      },
      children,
    ),
  ];
  const border = {
    borderWidth: "4px",
    borderStyle: "solid",
    borderColor: "#aa0000",
  };
  for (const corner of corners)
    pictures(
      `border${corner}RadiusY`,
      ["10px", "50%", "0px", "auto"],
      (style) =>
        box({ ...border, [`border${corner}Radius`]: "40px", ...style }),
    );
  const all = (horizontal: string, vertical: string): Style =>
    Object.fromEntries(
      corners.flatMap((corner) => [
        [`border${corner}Radius`, horizontal],
        [`border${corner}RadiusY`, vertical],
      ]),
    );
  const flat = all("40px", "15px");
  const scenes: [name: string, style: Style, children?: SceneNode[]][] = [
    ["fill", flat],
    ["overfull", all("90px", "30px")],
    [
      "uneven-border",
      { ...flat, ...border, borderLeftWidth: "12px", borderBottomWidth: "0px" },
    ],
    ["dashed-border", { ...flat, ...border, borderStyle: "dashed" }],
    [
      "outline",
      {
        ...flat,
        outlineWidth: "5px",
        outlineStyle: "solid",
        outlineColor: "#0000aa",
      },
    ],
    [
      "shadow",
      { ...flat, shadowX: "6px", shadowY: "6px", shadowColor: "#00000080" },
    ],
    ["inset-shadow", { ...flat, boxShadow: "inset 0 0 0 6px #00aa00" }],
    [
      "clip",
      { ...flat, overflowX: "hidden", overflowY: "hidden" },
      [div({ width: "120px", height: "80px", background: "#ff8800" })],
    ],
  ];
  for (const [name, style, children] of scenes)
    picture("borderTopLeftRadiusY", name, box(style, children));
}

// The outer edge of an outline around concave corners, and an outline wider than a corner.
for (const [name, style] of [
  ["-1-outline", { borderRadius: "30px", outlineWidth: "8px" }],
  [
    "-2-outline-offset",
    { borderRadius: "36px", outlineWidth: "6px", outlineOffset: "5px" },
  ],
  ["-1-outline-wide", { borderRadius: "8px", outlineWidth: "14px" }],
] as const)
  picture("cornerTopLeftShape", name, [
    div({
      position: "absolute",
      left: "40px",
      top: "34px",
      width: "130px",
      height: "80px",
      background: "#ddddff",
      outlineStyle: "solid",
      outlineColor: "#aa0000",
      cornerTopLeftShape: name.startsWith("-2") ? -2 : -1,
      cornerBottomRightShape: -1,
      ...style,
    }),
  ]);

{
  // A raised card: the published Material levels, one height between them, and colors.
  const card = (style: Style) => [
    div({
      position: "absolute",
      left: "50px",
      top: "40px",
      width: "120px",
      height: "70px",
      background: "#ffffff",
      borderRadius: "12px",
      ...style,
    }),
  ];
  pictures(
    "elevation",
    ["1px", "3px", "6px", "8px", "12px", "4px"],
    card,
    false,
  );
  pictures(
    "elevationSpotColor",
    ["#0000ff"],
    (style) => card({ elevation: "8px", ...style }),
    false,
  );
  pictures(
    "elevationAmbientColor",
    ["#ff0000"],
    (style) =>
      card({ elevation: "12px", boxShadow: "0 0 0 2px #00aa00", ...style }),
    false,
  );
}

pictures(
  "marginTrim",
  ["none", "block-start", "block-end", "block-start block-end"],
  (style) => [
    div(
      {
        width: "120px",
        borderWidth: "2px",
        borderStyle: "solid",
        background: "#ddddff",
        ...style,
      },
      [
        div({
          marginTop: "14px",
          marginBottom: "14px",
          height: "20px",
          background: "#8888cc",
        }),
        div({
          marginTop: "10px",
          marginBottom: "18px",
          height: "20px",
          background: "#8888cc",
        }),
      ],
    ),
  ],
  false,
);

{
  // Three anchored boxes: one that overflows its containing block, one whose anchor a scroll
  // container clips, and one whose default anchor is missing.
  const anchor = (style: Style) =>
    div({ width: "40px", height: "20px", background: "#8888cc", ...style });
  const target = (background: string, style: Style) =>
    div({
      position: "absolute",
      width: "30px",
      height: "30px",
      background,
      ...style,
    });
  const clipper = {
    overflowX: "hidden",
    overflowY: "hidden",
    width: "50px",
    height: "50px",
  };
  pictures(
    "placementVisibility",
    ["always", "anchor-valid", "anchor-visible", "no-overflow"],
    (style) => [
      div(
        {
          position: "relative",
          width: "200px",
          height: "120px",
          background: "#eeeeee",
        },
        [
          anchor({ anchorName: "--overflowing", marginStart: "150px" }),
          div({ ...clipper, background: "#ddddff" }, [
            anchor({ anchorName: "--clipped", marginTop: "60px" }),
          ]),
          target("#cc4444", {
            placementAnchor: "--overflowing",
            placementArea: "span-all right",
            ...style,
          }),
          target("#44aa44", {
            placementAnchor: "--clipped",
            placementArea: "center right",
            ...style,
          }),
          target("#4444cc", {
            placementAnchor: "--missing",
            top: "80px",
            left: "100px",
            ...style,
          }),
        ],
      ),
    ],
    false,
  );
}

{
  // A row of links to the sections of a scroller. Without `:target-current` rules the group
  // only decides which link is current; nothing is drawn differently.
  const link = (target: string) =>
    el(
      "a",
      {
        display: "inline-block",
        width: "40px",
        height: "20px",
        background: "#8888cc",
      },
      [],
      {
        href: `#${target}`,
      },
    );
  const section = (id: string, background: string) =>
    div({ height: "60px", background }, [], { id });
  pictures(
    "scrollMarkers",
    ["none", "auto"],
    (style) => [
      div({ width: "200px", ...style }, [link("one"), link("two")]),
      div({ overflowY: "auto", width: "200px", height: "60px" }, [
        section("one", "#ddddff"),
        section("two", "#ffdddd"),
      ]),
    ],
    false,
  );
}

pictures(
  "balancedLineCount",
  [1, 2, 3],
  (style) => [
    div(
      {
        display: "flex",
        wrap: "balance",
        width: "220px",
        background: "#eeeeee",
        ...style,
      },
      [60, 80, 40, 90, 50].map((width, index) =>
        div({
          width: `${width}px`,
          height: "20px",
          background: index % 2 ? "#8888cc" : "#cc8888",
        }),
      ),
    ),
  ],
  false,
);

// ---- Columns and dividers --------------------------------------------------------------

{
  const blocks = (count: number, style: Style = {}) =>
    Array.from({ length: count }, (_, index) =>
      div({
        height: "20px",
        background: index % 2 ? "#ccccff" : "#ffcccc",
        breakInside: "avoid",
        ...style,
      }),
    );
  const columns = (style: Style, count = 6, block: Style = {}) => [
    div(
      {
        columnCount: 3,
        columnGap: "20px",
        width: "210px",
        marginTop: "12px",
        marginStart: "12px",
        columnDividerStyle: "solid",
        columnDividerWidth: "4px",
        columnDividerColor: "#0000aa",
        ...style,
      },
      blocks(count, block),
    ),
  ];
  const styles = [
    "none",
    "hidden",
    "dotted",
    "dashed",
    "solid",
    "double",
    "groove",
    "ridge",
    "inset",
    "outset",
  ];
  pictures(
    "columnDividerStyle",
    styles,
    (style) =>
      columns(
        { columnDividerWidth: "8px", columnDividerColor: "#8080ff", ...style },
        9,
      ),
    false,
  );
  pictures(
    "columnDividerWidth",
    ["0px", "1px", "4px", "0.5em", "30px"],
    (style) => columns(style),
    false,
  );
  pictures(
    "columnDividerColor",
    ["currentcolor", "#ff0000", "#0000ff80"],
    (style) => columns(style),
    false,
  );

  const grid = (style: Style) => [
    div(
      {
        display: "grid",
        gridTemplateColumns: {
          kind: "tracks",
          tracks: [px(60), px(60), px(60)],
        },
        rowGap: "16px",
        columnGap: "16px",
        width: "212px",
        marginTop: "12px",
        marginStart: "12px",
        columnDividerStyle: "solid",
        columnDividerWidth: "4px",
        columnDividerColor: "#0000aa",
        rowDividerStyle: "solid",
        rowDividerWidth: "4px",
        rowDividerColor: "#cc0000",
        ...style,
      },
      [1, 2, 1, 1, 1, 2].map((width, index) =>
        div({
          height: "26px",
          gridColumnSpan: width,
          background: index % 2 ? "#ddddff" : "#ffdddd",
        }),
      ),
    ),
  ];
  pictures(
    "rowDividerStyle",
    styles,
    (style) =>
      grid({ rowDividerWidth: "8px", rowDividerColor: "#8080ff", ...style }),
    false,
  );
  pictures("rowDividerWidth", ["0px", "1px", "4px", "0.5em"], grid, false);
  pictures(
    "rowDividerColor",
    ["currentcolor", "#ff8800", "#0000ff80"],
    grid,
    false,
  );
  pictures(
    "dividerOverlap",
    ["row-over-column", "column-over-row"],
    grid,
    false,
  );
  for (const axis of ["column", "row"]) {
    pictures(
      `${axis}DividerBreak`,
      ["none", "normal", "intersection"],
      grid,
      false,
    );
    pictures(
      `${axis}DividerVisibility`,
      ["all", "around", "between", "normal"],
      (style) =>
        grid({
          gridTemplateRows: {
            kind: "tracks",
            tracks: [px(26), px(26), px(26), px(26)],
          },
          rowGap: "10px",
          ...style,
        }),
      false,
    );
    for (const inset of ["CapStart", "CapEnd", "JunctionStart", "JunctionEnd"])
      pictures(
        `${axis}DividerInset${inset}`,
        ["0px", "6px", "-6px", "50%", "overlap-join"],
        (style) => grid({ [`${axis}DividerBreak`]: "intersection", ...style }),
        false,
      );
  }

  const breaks = (style: Style) => [
    div(
      {
        columnCount: 3,
        columnGap: "20px",
        width: "220px",
        columnFill: "auto",
        height: "110px",
        background: "#eeeeee",
      },
      [
        ...blocks(1),
        div({ height: "20px", background: "#00aa00", ...style }),
        ...blocks(5),
      ],
    ),
  ];
  const breakValues = [
    "auto",
    "avoid",
    "avoid-page",
    "page",
    "left",
    "right",
    "recto",
    "verso",
    "avoid-column",
    "column",
  ];
  for (const property of ["breakBefore", "breakAfter"])
    pictures(property, breakValues, breaks, false);
  // The break would fall next to the green block, so the avoiding values have to move it.
  for (const name of ["auto", "avoid", "avoid-column"])
    picture("breakAfter", `${name}-at-the-end`, [
      div(
        {
          columnCount: 3,
          columnGap: "20px",
          width: "220px",
          columnFill: "auto",
          height: "60px",
          background: "#eeeeee",
        },
        [
          ...blocks(2),
          div({ height: "20px", background: "#00aa00", breakAfter: name }),
          ...blocks(3),
        ],
      ),
    ]);

  // Three lines fit under the block on the left, one line under the block on the right.
  const lines = (style: Style) =>
    [30, 76].map((height, index) =>
      div(
        {
          position: "absolute",
          left: `${index * 122}px`,
          columnCount: 2,
          columnGap: "14px",
          width: "114px",
          columnFill: "auto",
          height: "104px",
          background: "#eeeeee",
        },
        [
          div({ height: `${height}px`, background: "#ffcccc" }),
          div(style, "aa bb cc dd ee ff gg"),
        ],
      ),
    );
  pictures("minimumLinesBeforeBreak", [1, 2, 3, 4], lines);
  pictures("minimumLinesAfterBreak", [1, 2, 3, 4], (style) => [
    div(
      {
        columnCount: 2,
        columnGap: "20px",
        width: "200px",
        columnFill: "auto",
        height: "104px",
        background: "#eeeeee",
      },
      [div(style, "aa bb cc dd ee ff gg hh ii jj kk ll mm nn oo")],
    ),
  ]);
  const rows = (style: Style) =>
    columns(
      {
        width: "160px",
        columnFill: "auto",
        columnCount: 2,
        rowGap: "10px",
        ...style,
      },
      7,
    );
  pictures(
    "columnHeight",
    ["auto", "40px", "3em"],
    (style) => rows(style),
    false,
  );
  pictures(
    "columnWrap",
    ["auto", "nowrap", "wrap"],
    (style) => rows({ columnHeight: "40px", ...style }),
    false,
  );
}

// ---- Transforms ------------------------------------------------------------------------

{
  const card = {
    width: "90px",
    height: "60px",
    background: "#8888ff",
    borderWidth: "2px",
    borderStyle: "solid",
  };
  pictures(
    "backFaceVisibility",
    ["visible", "hidden"],
    (style) => [
      div({ ...card, transform: [turn(0, 1, 180)], ...style }, "Ag"),
      div({ ...card, transform: [turn(0, 1, 50)], ...style }, "Ag"),
      div(
        { ...card, height: "20px", transform: [turn(1, 0, 180)], ...style },
        "Moon",
      ),
    ],
    false,
  );
  pictures(
    "transformDepthMode",
    ["flat", "shared"],
    (style) => [
      div(
        {
          width: "120px",
          height: "70px",
          background: "#dddddd",
          transform: [turn(0, 1, 60)],
          ...style,
        },
        [
          div(
            {
              width: "80px",
              height: "50px",
              background: "#8888ff",
              transform: [turn(0, 1, -60)],
            },
            "Ag",
          ),
        ],
      ),
    ],
    false,
  );
  // Planes that cross are drawn in parts.
  picture("transformDepthMode", "shared-crossing", [
    div(
      {
        width: "120px",
        height: "90px",
        transformDepthMode: "shared",
        transform: [turn(1, 0, 20)],
      },
      [
        div({
          position: "absolute",
          top: "10px",
          left: "10px",
          width: "100px",
          height: "70px",
          background: "#ff8888",
          transform: [turn(0, 1, 45)],
        }),
        div({
          position: "absolute",
          top: "10px",
          left: "10px",
          width: "100px",
          height: "70px",
          background: "#8888ff",
          transform: [turn(0, 1, -45)],
        }),
      ],
    ),
  ]);
  const deep = (style: Style) => [
    div({ width: "160px", height: "120px", background: "#eeeeee", ...style }, [
      div({ ...card, transform: [turn(0, 1, 50)] }, "Ag"),
    ]),
  ];
  pictures(
    "perspectiveDistance",
    ["none", "80px", "300px", "10em", "20vw", "0px"],
    deep,
    false,
  );
  for (const property of ["perspectiveOriginX", "perspectiveOriginY"])
    pictures(
      property,
      ["50%", "0%", "100%", "20px", "-40px"],
      (style) => deep({ perspectiveDistance: "120px", ...style }),
      false,
    );
  pictures(
    "transformReferenceBox",
    ["contentBox", "borderBox", "fillBox", "strokeBox", "viewBox"],
    (style) => [
      svg([
        el(
          "rect",
          {
            fillPaint: "#8888ff",
            strokePaint: "#aa0000",
            strokeWidth: "10px",
            transform: [{ rotate: { degrees: 20 } }],
            transformOriginX: "0%",
            transformOriginY: "0%",
            ...style,
          },
          [],
          { x: "80", y: "30", width: "60", height: "40" },
        ),
      ]),
    ],
    false,
  );
  for (const name of ["contentBox", "borderBox"])
    picture("transformReferenceBox", `${name}-of-a-box`, [
      div({
        width: "60px",
        height: "40px",
        marginStart: "40px",
        marginTop: "20px",
        paddingStart: "30px",
        borderWidth: "8px",
        borderStyle: "solid",
        background: "#ddddff",
        transform: [{ rotate: { degrees: 20 } }],
        transformOriginX: "0%",
        transformOriginY: "0%",
        transformReferenceBox: name,
      }),
    ]);
}

// ---- Paint -----------------------------------------------------------------------------

{
  const stripes = ["#ff8000", "#4080c0", "#808080", "#000000", "#ffffff"].map(
    (color, index) =>
      div({
        position: "absolute",
        left: `${index * 40}px`,
        top: "0px",
        width: "40px",
        height: "90px",
        background: color,
      }),
  );
  const over = {
    position: "absolute",
    left: "10px",
    top: "30px",
    width: "190px",
    height: "90px",
  };
  const blend = (style: Style) => [
    ...stripes,
    div({ ...over, background: "#40c080", ...style }, "Ag Moon"),
  ];
  pictures(
    "blendMode",
    [
      "normal",
      "multiply",
      "screen",
      "overlay",
      "darken",
      "lighten",
      "color-dodge",
      "color-burn",
      "hard-light",
      "soft-light",
      "difference",
      "exclusion",
      "hue",
      "saturation",
      "color",
      "luminosity",
      "plus-lighter",
    ],
    blend,
    false,
  );
  picture(
    "blendMode",
    "multiply-transparent",
    blend({ background: "#40c08080", blendMode: "multiply" }),
  );
  picture(
    "blendMode",
    "multiply-opacity",
    blend({ opacity: 0.5, blendMode: "multiply" }),
  );
  picture("blendMode", "difference-text", [
    ...stripes,
    div(
      {
        ...over,
        color: "#ffffff",
        fontSize: "40px",
        lineHeight: "50px",
        blendMode: "difference",
      },
      "Ag Moon",
    ),
  ]);
  // Compositing 1 §2.1: an isolated group keeps the content behind it out of the blending.
  picture("blendMode", "multiply-isolated", [
    ...stripes,
    div(
      { position: "absolute", top: "0px", left: "0px", isolation: "isolate" },
      [
        div({ width: "120px", height: "60px", background: "#c0c0ff" }),
        div({ ...over, background: "#40c080", blendMode: "multiply" }),
      ],
    ),
  ]);
}

{
  const image = (style: Style) => [
    el("img", { width: "83px", height: "70px", ...style }, [], {
      src: CHECKER,
      assetSrc: CHECKER,
      alt: "",
      intrinsicWidth: 5,
      intrinsicHeight: 4,
    }),
    div({
      width: "83px",
      height: "60px",
      fillLayers: {
        kind: "fillLayers",
        layers: [{ paint: checkerPaint, size: { kind: "cover" } }],
      },
      ...style,
    }),
  ];
  pictures("imageSampling", ["auto", "crisp-edges", "pixelated"], image);

  // Four colors stored lying down. Exif 6 asks for a turn by 90 degrees clockwise.
  const turned = png(
    40,
    24,
    (x, y) =>
      [
        [255, 0, 0],
        [0, 160, 0],
        [0, 0, 255],
        [255, 200, 0],
      ][(y < 12 ? 0 : 2) + (x < 20 ? 0 : 1)] as number[],
    6,
  );
  const asset = `asset-${createHash("sha256").update(turned).digest("hex")}.png`;
  files.set(asset, turned);
  // Chrome has no turns and mirroring by hand.
  pictures("imageOrientation", ["from-image", "none"], (style) => [
    el("img", { display: "block", ...style }, [], {
      src: asset,
      assetSrc: asset,
      alt: "",
      intrinsicWidth: 24,
      intrinsicHeight: 40,
      intrinsicOrientation: 6,
    }),
    el("img", { display: "block", width: "60px", ...style }, [], {
      src: asset,
      assetSrc: asset,
      alt: "",
      intrinsicWidth: 24,
      intrinsicHeight: 40,
      intrinsicOrientation: 6,
    }),
  ]);
}
pictures(
  "dynamicRangeLimit",
  ["no-limit", "constrained", "standard"],
  (style) => [
    div(
      { width: "80px", height: "40px", background: "#ff8000", ...style },
      "Ag",
    ),
  ],
);
pictures(
  "systemColorOverride",
  ["auto", "none", "preserve-parent-color"],
  (style) => [
    div(
      {
        width: "120px",
        background: "#ffdd88",
        color: "#0000aa",
        borderWidth: "2px",
        borderStyle: "solid",
        ...style,
      },
      "Ag Moon",
    ),
  ],
);

{
  const controls = (style: Style) => [
    div(style, [
      el("input", { marginStart: "4px" }, [], {
        type: "checkbox",
        checked: true,
      }),
      el("input", { marginStart: "4px" }, [], { type: "checkbox" }),
      el("input", { marginStart: "4px" }, [], { type: "radio", checked: true }),
      el("input", { width: "100px" }, [], { type: "range", value: "40" }),
      el("progress", { width: "120px", height: "16px" }, [], { value: "0.6" }),
    ]),
  ];
  pictures(
    "accentColor",
    ["auto", "#ff0000", "#ffdd00", "currentcolor"],
    controls,
  );
  pictures("colorScheme", ["normal", "light", "dark"], (style) => [
    div(style, [
      el("input", { width: "120px" }, [], { type: "text", value: "Ag" }),
      el("input", {}, [], { type: "checkbox" }),
      el("button", {}, "Go"),
    ]),
  ]);
  // The text cursor of the field with the focus, and the ring around it.
  const field = (props: Json) => (style: Style) => [
    el("input", { width: "160px", fontSize: "30px", ...style }, [], {
      type: "text",
      "data-dui-control-focused": "true",
      ...props,
    }),
  ];
  pictures(
    "caretColor",
    ["auto", "#ff0000", "currentcolor"],
    field({ value: "Ag" }),
  );
  pictures(
    "caretShape",
    ["auto", "bar", "block", "underscore"],
    field({ value: "Ag" }),
  );
  picture(
    "caretShape",
    "block-empty",
    field({})({ caretShape: "block", caretColor: "#00aa00" }),
  );
  picture(
    "outlineStyle",
    "auto-field",
    field({ value: "Ag" })({ outlineStyle: "auto" }),
  );
  for (const [name, style] of Object.entries<Style>({
    plain: {},
    color: { outlineColor: "#ff0000", outlineWidth: "6px" },
    offset: { outlineOffset: "6px" },
    border: {
      borderWidth: "3px",
      borderStyle: "solid",
      borderColor: "#888888",
    },
    round: { borderTopLeftRadius: "12px", borderBottomRightRadius: "30px" },
  }))
    picture("outlineStyle", `auto-${name}`, [
      div(
        {
          marginTop: "12px",
          marginStart: "12px",
          width: "80px",
          height: "40px",
          outlineStyle: "auto",
          ...style,
        },
        "Ag",
      ),
    ]);
  // CSS Color Adjust 1 §2.2: the scheme of the root element also colors the canvas.
  for (const name of ["light", "dark"]) {
    const page = div(
      { width: "240px", height: "160px", fontSize: "20px", colorScheme: name },
      "Ag Moon",
    );
    number(page, "root");
    files.set(
      `style.colorScheme--${name}-page.json`,
      `${JSON.stringify(baseModel(page), null, 1)}\n`,
    );
  }
}

{
  const list = (style: Style, extra: Style = {}) => [
    el(
      "ul",
      {
        fontFamily: "Arial",
        marginTop: "0px",
        marginBottom: "0px",
        paddingStart: "50px",
        ...extra,
      },
      [
        el("li", { background: "#eeeeee", ...style }, "one"),
        el("li", { background: "#ddddff", ...style }, "two"),
      ],
    ),
  ];
  const image = (paint: Json, width?: number, height?: number): Json => ({
    kind: "image",
    paint,
    ...(width ? { intrinsicWidth: width, intrinsicHeight: height } : {}),
  });
  const colors = image(gradient(90, "#ff0000", "#0000ff"));
  const dots = image(checkerPaint, 5, 4);
  for (const [name, entry] of [
    ["none", "none"],
    ["gradient", colors],
    ["picture", dots],
  ] as const) {
    picture("listStyleImage", name, list({ listStyleImage: entry }));
    picture(
      "listStyleImage",
      `${name}-inside`,
      list({ listStyleImage: entry, listStylePosition: "inside" }),
    );
  }
  picture(
    "listStyleImage",
    "svg",
    list({ listStyleImage: image(redSvgPaint, 20, 10) }),
  );
  picture(
    "listStyleImage",
    "inherit",
    list({ listStyleImage: "inherit" }, { listStyleImage: colors }),
  );
}

// ---- Vector drawings -------------------------------------------------------------------

{
  const star = "M60 10 L90 100 L15 45 L105 45 L30 100 Z";
  const shape = (style: Style, props: Json, tag = "path") =>
    el(tag, style, [], props);
  const blue = { fillPaint: "#4040ff" };
  pictures("fillRule", ["nonzero", "evenodd"], (style) => [
    svg([shape({ ...blue, ...style }, { d: star })]),
  ]);
  pictures("clipFillRule", ["nonzero", "evenodd"], (style) => [
    svg([
      el("clipPath", {}, [shape(style, { d: star })], { id: "clip" }),
      shape(
        blue,
        { width: "120", height: "110", clipPath: "url(#clip)" },
        "rect",
      ),
    ]),
  ]);

  const lengths = ["30px", "25%", "2em", "1.75rem", "10vw", "0px"];
  const circle = (style: Style) => [
    svg([
      shape({ ...blue, ...style }, { cx: "70", cy: "60", r: "12" }, "circle"),
    ]),
  ];
  pictures("shapeRadius", lengths, circle, false);
  pictures("shapeCenterX", [...lengths, "-5px"], circle, false);
  pictures("shapeCenterY", [...lengths, "-5px"], circle, false);
  const rect = (style: Style) => [
    svg([
      shape(
        { ...blue, ...style },
        { x: "20", y: "20", width: "110", height: "70" },
        "rect",
      ),
    ]),
  ];
  pictures("shapeX", [...lengths, "-15px"], rect, false);
  pictures("shapeY", [...lengths, "-15px"], rect, false);
  pictures("shapeRadiusX", ["auto", ...lengths], rect, false);
  pictures("shapeRadiusY", ["auto", ...lengths], rect, false);
  for (const property of ["shapeRadiusX", "shapeRadiusY"])
    picture(property, "of-an-ellipse", [
      svg([
        shape(
          { ...blue, [property]: "40px" },
          { cx: "70", cy: "60", rx: "20", ry: "20" },
          "ellipse",
        ),
      ]),
    ]);

  const stops = (style: Style) => [
    svg([
      el(
        "linearGradient",
        {},
        [
          shape({ gradientStopColor: "#ff0000" }, { offset: "0" }, "stop"),
          shape(
            { gradientStopColor: "#00aa00", ...style },
            { offset: "1" },
            "stop",
          ),
        ],
        { id: "paint" },
      ),
      shape({}, { width: "150", height: "80", fill: "url(#paint)" }, "rect"),
    ]),
  ];
  pictures(
    "gradientStopColor",
    ["#0000ff", "#0000ff40", "currentcolor"],
    stops,
    false,
  );
  pictures("gradientStopOpacity", [1, 0.5, 0], stops, false);
  pictures(
    "vectorColorInterpolation",
    ["auto", "srgb", "linear-rgb"],
    (style) => [
      svg([
        el(
          "linearGradient",
          style,
          [
            shape({ gradientStopColor: "#ff0000" }, { offset: "0" }, "stop"),
            shape({ gradientStopColor: "#00ff00" }, { offset: "1" }, "stop"),
          ],
          { id: "paint" },
        ),
        shape(
          style,
          { width: "150", height: "80", fill: "url(#paint)" },
          "rect",
        ),
      ]),
    ],
  );

  const filtered = (style: Style, primitive: (style: Style) => SceneNode) => [
    svg([
      el("filter", {}, [primitive(style)], {
        id: "effect",
        x: "0",
        y: "0",
        width: "1",
        height: "1",
      }),
      shape(
        { fillPaint: "#808080" },
        { width: "120", height: "70", filter: "url(#effect)" },
        "rect",
      ),
    ]),
  ];
  const flood = (style: Style) =>
    filtered(style, (own) =>
      shape({ filterFloodColor: "#00aa00", ...own }, {}, "feFlood"),
    );
  pictures(
    "filterFloodColor",
    ["#ff0000", "#0000ff80", "currentcolor"],
    flood,
    false,
  );
  pictures("filterFloodOpacity", [1, 0.5, 0], flood, false);
  pictures(
    "filterLightingColor",
    ["#ffffff", "#ff8000", "currentcolor"],
    (style) =>
      filtered(style, (own) =>
        el(
          "feDiffuseLighting",
          own,
          [el("feDistantLight", {}, [], { azimuth: "0", elevation: "50" })],
          { surfaceScale: "1" },
        ),
      ),
    false,
  );
  pictures("filterColorSpace", ["auto", "srgb", "linear-srgb"], (style) =>
    filtered(style, (own) =>
      el("feComponentTransfer", own, [
        el("feFuncR", {}, [], { type: "linear", slope: "0.4" }),
      ]),
    ),
  );

  pictures(
    "maskChannel",
    ["luminance", "alpha"],
    (style) => [
      svg([
        el(
          "mask",
          style,
          [
            shape(
              { fillPaint: "#ffffff" },
              { width: "50", height: "80" },
              "rect",
            ),
            shape(
              { fillPaint: "#ff0000" },
              { x: "50", width: "50", height: "80" },
              "rect",
            ),
            shape(
              { fillPaint: "#00000080" },
              { x: "100", width: "50", height: "80" },
              "rect",
            ),
          ],
          { id: "mask" },
        ),
        shape(blue, { width: "150", height: "80", mask: "url(#mask)" }, "rect"),
      ]),
    ],
    false,
  );

  pictures(
    "paintOrder",
    [
      "fill stroke markers",
      "fill markers stroke",
      "stroke fill markers",
      "stroke markers fill",
      "markers fill stroke",
      "markers stroke fill",
    ],
    (style) => [
      svg([
        el(
          "marker",
          {},
          [
            shape(
              { fillPaint: "#00aa00" },
              { cx: "4", cy: "4", r: "4" },
              "circle",
            ),
          ],
          {
            id: "dot",
            markerWidth: "8",
            markerHeight: "8",
            refX: "4",
            refY: "4",
            markerUnits: "userSpaceOnUse",
            viewBox: "0 0 8 8",
            overflow: "visible",
          },
        ),
        shape(
          {
            fillPaint: "#ffcc00",
            strokePaint: "#0000ff",
            strokeWidth: "12px",
            ...style,
          },
          {
            d: "M20 20 L110 20 L70 70 Z",
            markerStart: "url(#dot)",
            markerMid: "url(#dot)",
            markerEnd: "url(#dot)",
          },
        ),
        el(
          "text",
          {
            fillPaint: "#ffcc00",
            strokePaint: "#0000ff",
            strokeWidth: "6px",
            fontSize: "40px",
            ...style,
          },
          "Ag",
          { x: "120", y: "70" },
        ),
      ]),
    ],
  );
  picture("paintOrder", "stroke-fill-markers-of-a-box", [
    div(
      {
        fontSize: "48px",
        lineHeight: "60px",
        color: "#ffcc00",
        textStrokeWidth: "6px",
        textStrokeColor: "#0000ff",
        paintOrder: "stroke fill markers",
      },
      "Ag",
    ),
  ]);

  // The markers of a path, set by the style properties (SVG 2 §13.7): where each one is
  // drawn, how it turns (orient), its units, and its viewBox and reference point.
  {
    const marker = (id: string, props: Json, children: SceneNode[]) =>
      el("marker", {}, children, { id, overflow: "visible", ...props });
    const arrow = (style: Style = { fillPaint: "#d02020" }) =>
      el("path", style, [], { d: "M0 0 L10 5 L0 10 Z" });
    const dot = el("circle", { fillPaint: "#20a040" }, [], {
      cx: "3",
      cy: "3",
      r: "3",
    });
    const path = (style: Style, d: string, extra: Style = {}) =>
      el(
        "path",
        {
          fillPaint: "none",
          strokePaint: "#2050c0",
          strokeWidth: "2px",
          ...extra,
          ...style,
        },
        [],
        { d },
      );
    const sharp = {
      markerWidth: "10",
      markerHeight: "10",
      refX: "5",
      refY: "5",
      markerUnits: "userSpaceOnUse",
    };
    const markers = [
      marker("arrow", { ...sharp, orient: "auto" }, [arrow()]),
      marker("arrow-reverse", { ...sharp, orient: "auto-start-reverse" }, [
        arrow(),
      ]),
      marker("arrow-angle", { ...sharp, orient: "30" }, [arrow()]),
      marker(
        "dot",
        { markerWidth: "6", markerHeight: "6", refX: "3", refY: "3" },
        [dot],
      ),
      marker(
        "scaled",
        {
          viewBox: "0 0 20 20",
          markerWidth: "12",
          markerHeight: "12",
          refX: "20",
          refY: "10",
          markerUnits: "userSpaceOnUse",
          orient: "auto",
        },
        [
          el("path", { fillPaint: "#8020c0" }, [], {
            d: "M0 0 L20 10 L0 20 L5 10 Z",
          }),
        ],
      ),
    ];
    const scene = (style: Style, d = "M30 110 L90 40 L170 90") => [
      svg([...markers, path(style, d, { fillPaint: "#f0e0a0" })]),
    ];
    pictures(
      "pathMarkerStart",
      [
        "none",
        ["orient-auto", "#arrow"],
        ["auto-start-reverse", "#arrow-reverse"],
        ["angle", "#arrow-angle"],
      ],
      (style) => scene(style),
    );
    pictures(
      "pathMarkerMid",
      [
        ["on-lines", "#arrow"],
        ["stroke-width-units", "#dot"],
      ],
      (style) => scene(style, "M20 100 L60 40 L100 100 L140 40 L180 100"),
    );
    picture(
      "pathMarkerMid",
      "on-curves",
      scene(
        { pathMarkerMid: "#arrow" },
        "M20 110 Q50 20 90 70 C120 110 150 20 180 60 S190 120 160 120",
      ),
    );
    picture(
      "pathMarkerMid",
      "on-arcs",
      scene(
        { pathMarkerMid: "#arrow" },
        "M20 100 A40 30 0 0 1 100 70 A30 30 0 1 0 170 60",
      ),
    );
    // Context paint (`context-fill`, `context-stroke`) stays unresolved in the model, so no
    // picture shows it.
    pictures(
      "pathMarkerEnd",
      [
        ["viewbox-and-reference", "#scaled"],
        ["arrow", "#arrow"],
      ],
      (style) => scene(style),
    );
    picture("pathMarkerEnd", "on-a-line", [
      svg([
        ...markers,
        el(
          "line",
          {
            strokePaint: "#2050c0",
            strokeWidth: "3px",
            pathMarkerEnd: "#arrow",
            pathMarkerStart: "#dot",
          },
          [],
          { x1: "30", y1: "30", x2: "170", y2: "110" },
        ),
      ]),
    ]);
  }

  pictures(
    "strokeScaling",
    ["scaled", "fixed"],
    (style) => [
      svg(
        [
          shape(
            {
              fillPaint: "#ffcc00",
              strokePaint: "#0000ff",
              strokeWidth: "4px",
              ...style,
            },
            { d: "M5 5 L45 5 L25 30 Z" },
          ),
        ],
        { viewBox: "0 0 50 35" },
      ),
    ],
    false,
  );
  pictures("edgeRendering", ["auto", "speed", "crisp", "precise"], (style) => [
    svg([
      shape(
        { ...blue, ...style },
        { cx: "50.5", cy: "50.5", r: "30" },
        "circle",
      ),
      shape(
        { strokePaint: "#aa0000", strokeWidth: "3px", ...style },
        { x1: "90", y1: "10.5", x2: "150", y2: "90" },
        "line",
      ),
    ]),
  ]);

  const guide = (at: Json) =>
    shape({ strokePaint: "#ff0000", strokeWidth: "1px" }, at, "line");
  pictures("textAnchor", ["start", "middle", "end"], (style) => [
    svg([
      guide({ x1: "90", y1: "0", x2: "90", y2: "120" }),
      el("text", { fontSize: "20px", ...style }, "Ag Moon", {
        x: "90",
        y: "40",
      }),
      el(
        "text",
        { fontSize: "20px", writingDirection: "rtl", ...style },
        "אבג",
        {
          x: "90",
          y: "80",
        },
      ),
    ]),
  ]);
  // The outline of a path and the view box of a drawing as styles (SVG 2 §9.2, §8.6).
  const segments = (...points: [number, number][]): Json => ({
    kind: "clipShape",
    clips: [
      {
        shape: {
          path: {
            segments: [
              ...points.map(([x, y], index) => ({
                kind: index ? "line" : "move",
                x,
                y,
              })),
              { kind: "close" },
            ],
          },
        },
      },
    ],
  });
  const triangle = segments([20, 20], [180, 40], [60, 120]);
  picture("pathData", "path", [
    svg([el("path", { fillPaint: "#0080ff", pathData: triangle })]),
  ]);
  picture("pathData", "over-the-attribute", [
    svg([
      el("path", { fillPaint: "#0080ff", pathData: triangle }, [], {
        d: "M10 10 H190 V130 H10 Z",
      }),
    ]),
  ]);
  picture("pathData", "none", [
    svg([
      el("path", { fillPaint: "#0080ff", pathData: "none" }, [], {
        d: "M10 10 H190 V130 H10 Z",
      }),
    ]),
  ]);
  const viewBox = (
    x: number,
    y: number,
    width: number,
    height: number,
  ): Json => ({
    kind: "clipShape",
    clips: [
      {
        shape: {
          xywh: { x: px(x), y: px(y), width: px(width), height: px(height) },
        },
      },
    ],
  });
  for (const [name, box] of [
    ["zoom", viewBox(0, 0, 100, 70)],
    ["offset", viewBox(-20, -10, 200, 140)],
    ["letterbox", viewBox(0, 0, 100, 100)],
  ] as const)
    picture("vectorViewBox", name, [
      el(
        "svg",
        { display: "block", vectorViewBox: box },
        [
          el("path", { fillPaint: "#0080ff", pathData: triangle }),
          el("circle", { fillPaint: "#ff8000" }, [], {
            cx: "50",
            cy: "35",
            r: "20",
          }),
        ],
        { width: "200", height: "140" },
      ),
    ]);
  // Strokes on one side of their outline and wavy strokes, against the plain SVG that
  // draws them (`apart-strokes.ts`).
  const ring = {
    fillPaint: "#ffd080",
    strokePaint: "#0040c0",
    strokeWidth: "8px",
  };
  for (const [name, side] of [
    ["inside", -1],
    ["outside", 1],
  ] as const) {
    picture("strokeAlignment", `${name}-of-a-circle`, [
      svg([
        el("circle", { ...ring, strokeAlignment: side }, [], {
          cx: "100",
          cy: "70",
          r: "40",
        }),
      ]),
    ]);
    picture("strokeAlignment", `${name}-of-a-star`, [
      svg([
        el(
          "path",
          { ...ring, strokeLineJoin: "round", strokeAlignment: side },
          [],
          {
            d: "M100 20 L130 110 L55 55 L145 55 L70 110 Z",
          },
        ),
      ]),
    ]);
  }
  const wavy = {
    fillPaint: "none",
    strokePaint: "#0040c0",
    strokeWidth: "3px",
  };
  picture("strokeWaveAmplitude", "along-a-line", [
    svg([
      el(
        "line",
        { ...wavy, strokeWaveAmplitude: "6px", strokeWaveLength: "24px" },
        [],
        {
          x1: "20",
          y1: "70",
          x2: "180",
          y2: "70",
        },
      ),
    ]),
  ]);
  picture("strokeWaveLength", "around-a-circle", [
    svg([
      el(
        "circle",
        { ...wavy, strokeWaveAmplitude: "4px", strokeWaveLength: "20px" },
        [],
        {
          cx: "100",
          cy: "70",
          r: "45",
        },
      ),
    ]),
  ]);
  picture("strokeWaveAmplitude", "with-round-caps", [
    svg([
      el(
        "path",
        {
          ...wavy,
          strokeLineCap: "round",
          strokeWaveAmplitude: "5px",
          strokeWaveLength: "30px",
        },
        [],
        { d: "M20 110 C60 20 140 20 180 110" },
      ),
    ]),
  ]);
  // A drawing takes its text direction from the page around it (SVG 2 §11.10.1).
  for (const anchor of ["start", "end"])
    picture("writingDirection", `page-rtl-into-a-drawing-${anchor}`, [
      div({ writingDirection: "rtl" }, [
        svg([
          guide({ x1: "90", y1: "0", x2: "90", y2: "120" }),
          el("text", { fontSize: "20px", textAnchor: anchor }, "אבג", {
            x: "90",
            y: "60",
          }),
        ]),
      ]),
    ]);
  const baselines = [
    "alphabetic",
    "ideographic",
    "middle",
    "central",
    "mathematical",
    "hanging",
    "text-top",
    "text-bottom",
  ];
  pictures("dominantBaseline", ["auto", ...baselines], (style) => [
    svg([
      guide({ x1: "0", y1: "60", x2: "180", y2: "60" }),
      el("text", { fontSize: "36px", ...style }, "Agx", { x: "10", y: "60" }),
    ]),
  ]);
  pictures(
    "alignmentBaseline",
    ["baseline", ...baselines],
    (style) => [
      svg([
        guide({ x1: "0", y1: "60", x2: "180", y2: "60" }),
        el(
          "text",
          { fontSize: "36px" },
          [
            el("tspan", {}, "Ag"),
            el("tspan", { fontSize: "24px", ...style }, "xg"),
          ],
          { x: "10", y: "60" },
        ),
      ]),
    ],
    false,
  );
}

// ---- More values of layered and shaped styles ------------------------------------------
// The generated cells hold one simple value of each of these; a page uses many.

{
  type Layer = Json;
  const layers = (...list: Layer[]): Json => ({
    kind: "fillLayers",
    layers: list,
  });
  const stop = (color: string, start?: Json, end?: Json): Json => ({
    color,
    ...(start ? { start } : {}),
    ...(end ? { end } : {}),
  });
  const percent = (amount: number): Json => ({
    value: amount,
    unit: "percent",
  });
  const at = (x: number, y: number): Json => ({
    x: { alignment: x },
    y: { alignment: y },
  });
  const linear = (angle: number, stops: Json[], more: Json = {}): Json => ({
    kind: "linearGradient",
    angle,
    stops,
    ...more,
  });
  const radial = (
    more: Json,
    stops = [stop("#ffcc00"), stop("#0040ff")],
  ): Json => ({
    kind: "radialGradient",
    shape: "ellipse",
    extent: "farthestCorner",
    center: at(0.5, 0.5),
    stops,
    ...more,
  });
  const conic = (
    more: Json,
    stops = [stop("#ffcc00"), stop("#0040ff")],
  ): Json => ({
    kind: "conicGradient",
    fromAngle: 0,
    center: at(0.5, 0.5),
    stops,
    ...more,
  });
  const redBlue = [stop("#ff0000"), stop("#0000ff")];
  const once = { x: "noRepeat", y: "noRepeat" };
  const tile = { kind: "explicit", width: px(50), height: px(30) };
  const dots = {
    paint: checkerPaint,
    size: { kind: "explicit", width: px(25), height: px(20) },
  };
  const paints: Record<string, Json> = {
    "linear-0": layers({ paint: linear(0, redBlue) }),
    "linear-45": layers({ paint: linear(45, redBlue) }),
    "linear-to-corner": layers({
      paint: linear(135, redBlue, { corner: "bottomRight" }),
    }),
    "linear-stops": layers({
      paint: linear(90, [
        stop("#ff0000", percent(20)),
        stop("#ffff00", px(80), px(110)),
        stop("#0000ff80"),
      ]),
    }),
    "linear-hint": layers({
      paint: linear(90, [
        { color: "#ff0000", hint: percent(20) },
        stop("#0000ff"),
      ]),
    }),
    "linear-hard-stops": layers({
      paint: linear(90, [
        stop("#ff0000", percent(0), percent(50)),
        stop("#0000ff", percent(50), percent(100)),
      ]),
    }),
    "linear-to-transparent": layers({
      paint: linear(90, [stop("#ff0000"), stop("#00000000")]),
    }),
    "linear-repeating": layers({
      paint: linear(
        45,
        [stop("#ff0000", px(0), px(8)), stop("#ffff00", px(8), px(16))],
        {
          repeating: true,
        },
      ),
    }),
    "linear-in-oklch": layers({
      paint: linear(90, redBlue, { interpolation: { space: "oklch" } }),
    }),
    "linear-in-oklab": layers({
      paint: linear(90, redBlue, { interpolation: { space: "oklab" } }),
    }),
    "linear-in-hsl-longer": layers({
      paint: linear(90, redBlue, {
        interpolation: { space: "hsl", hue: "longer" },
      }),
    }),
    "radial-ellipse": layers({ paint: radial({}) }),
    "radial-circle": layers({ paint: radial({ shape: "circle" }) }),
    "radial-closest-side": layers({
      paint: radial({
        shape: "circle",
        extent: "closestSide",
        center: at(0.3, 0.5),
      }),
    }),
    "radial-closest-corner": layers({
      paint: radial({ extent: "closestCorner", center: at(0.3, 0.4) }),
    }),
    "radial-farthest-side": layers({
      paint: radial({ extent: "farthestSide", center: at(0.3, 0.4) }),
    }),
    "radial-radius": layers({
      paint: radial({ radius: { x: px(40), y: percent(25) } }),
    }),
    "radial-repeating": layers({
      paint: radial({ shape: "circle", repeating: true }, [
        stop("#ffcc00", px(0)),
        stop("#0040ff", px(20)),
      ]),
    }),
    conic: layers({ paint: conic({}) }),
    "conic-from-45": layers({
      paint: conic({ fromAngle: 45, center: at(0.25, 0.5) }),
    }),
    "conic-hard-stops": layers({
      paint: conic({}, [
        stop("#ffcc00", percent(0), percent(30)),
        stop("#0040ff", percent(30), percent(100)),
      ]),
    }),
    "conic-repeating": layers({
      paint: conic({ repeating: true }, [
        stop("#ffcc00", percent(0), percent(10)),
        stop("#0040ff", percent(10), percent(20)),
      ]),
    }),
    image: layers({ paint: checkerPaint }),
    "image-cover": layers({ paint: checkerPaint, size: { kind: "cover" } }),
    "image-contain": layers({
      paint: checkerPaint,
      size: { kind: "contain" },
      repeat: once,
    }),
    "image-tiles": layers(dots),
    "image-one-axis": layers({
      paint: checkerPaint,
      size: { kind: "explicit", width: px(40) },
    }),
    "repeat-no": layers({
      paint: linear(45, redBlue),
      size: tile,
      repeat: once,
    }),
    "repeat-x": layers({
      paint: linear(45, redBlue),
      size: tile,
      repeat: { x: "repeat", y: "noRepeat" },
    }),
    "repeat-y": layers({
      paint: linear(45, redBlue),
      size: tile,
      repeat: { x: "noRepeat", y: "repeat" },
    }),
    "repeat-space": layers({
      paint: linear(45, redBlue),
      size: tile,
      repeat: { x: "space", y: "space" },
    }),
    "repeat-round": layers({
      paint: linear(45, redBlue),
      size: tile,
      repeat: { x: "round", y: "round" },
    }),
    "position-center": layers({
      paint: linear(45, redBlue),
      size: tile,
      repeat: once,
      position: at(0.5, 0.5),
    }),
    "position-end": layers({
      paint: linear(45, redBlue),
      size: tile,
      repeat: once,
      position: at(1, 1),
    }),
    "position-offset": layers({
      paint: linear(45, redBlue),
      size: tile,
      repeat: once,
      position: {
        x: { alignment: 1, offset: px(-10) },
        y: { alignment: 0, offset: px(14) },
      },
    }),
    "position-of-tiles": layers({
      paint: linear(45, redBlue),
      size: tile,
      position: at(0.5, 0.5),
    }),
    "clip-padding-box": layers({
      paint: linear(45, redBlue),
      clip: "paddingBox",
    }),
    "clip-content-box": layers({
      paint: linear(45, redBlue),
      clip: "contentBox",
    }),
    "origin-border-box": layers({
      paint: linear(45, redBlue),
      size: tile,
      repeat: once,
      origin: "borderBox",
    }),
    "origin-content-box": layers({
      paint: linear(45, redBlue),
      size: tile,
      repeat: once,
      origin: "contentBox",
    }),
    "several-layers": layers(
      { paint: { kind: "solid", color: "#eeeecc" } },
      {
        paint: linear(90, redBlue),
        size: { kind: "explicit", width: percent(100), height: px(30) },
        repeat: once,
      },
      {
        paint: radial({}, [stop("#00aa00"), stop("#00aa0000", percent(60))]),
        size: tile,
        position: at(1, 1),
        repeat: once,
      },
    ),
    ...Object.fromEntries(
      ["multiply", "screen", "overlay", "difference", "luminosity"].map(
        (blendMode) => [
          `blend-${blendMode}`,
          layers(
            { paint: linear(90, redBlue) },
            { paint: linear(0, [stop("#ffcc00"), stop("#008040")]), blendMode },
          ),
        ],
      ),
    ),
  };
  for (const [name, fillLayers] of Object.entries(paints))
    picture("fillLayers", name, [
      div({
        width: "180px",
        height: "110px",
        paddingTop: "10px",
        paddingStart: "10px",
        borderWidth: "10px",
        borderStyle: "dashed",
        borderColor: "#33333380",
        boxSizing: "border-box",
        fillLayers,
      }),
    ]);

  // Masking 1: the coverage comes from the alpha or the luminance of the mask layers.
  const fade = linear(90, [stop("#000000"), stop("#00000000")]);
  const grey = linear(90, [stop("#ffffff"), stop("#000000")]);
  const half = { kind: "explicit", width: percent(60), height: percent(100) };
  const left = {
    paint: linear(90, [stop("#000000"), stop("#000000")]),
    size: half,
    repeat: once,
  };
  const right = { ...left, position: at(1, 0) };
  const masks: Record<string, Json> = {
    none: layers(),
    linear: layers({ paint: fade }),
    radial: layers({
      paint: radial({}, [
        stop("#000000", percent(50)),
        stop("#00000000", percent(51)),
      ]),
    }),
    luminance: layers({ paint: grey, mode: "luminance" }),
    alpha: layers({ paint: grey, mode: "alpha" }),
    "image-tiles": layers({
      paint: linear(45, [stop("#000000"), stop("#00000000")]),
      size: tile,
    }),
    "content-box": layers({
      paint: linear(90, [stop("#000000"), stop("#000000")]),
      clip: "contentBox",
    }),
    "no-repeat": layers({
      paint: fade,
      size: tile,
      repeat: once,
      position: at(0.5, 0.5),
    }),
    ...Object.fromEntries(
      ["add", "subtract", "intersect", "exclude"].map((composite) => [
        composite,
        layers(right, { ...left, composite }),
      ]),
    ),
  };
  for (const [name, maskLayers] of Object.entries(masks))
    picture("maskLayers", name, [
      div(
        {
          width: "160px",
          height: "80px",
          paddingTop: "12px",
          paddingStart: "12px",
          background: "#4080ff",
          maskLayers,
        },
        "Ag Moon",
      ),
    ]);

  // Backgrounds 3 §6: the four edges of a nine-slice image.
  const edges = (amount: Json | number | string): Json => ({
    top: amount,
    right: amount,
    bottom: amount,
    left: amount,
  });
  const slice = (more: Json): Json => ({
    kind: "nineSlice",
    source: linear(45, redBlue),
    slice: edges(12),
    width: edges(1),
    outset: edges(0),
    repeat: { x: "stretch", y: "stretch" },
    ...more,
  });
  const frames: Record<string, Json | string> = {
    none: "none",
    gradient: slice({}),
    fill: slice({ fill: true }),
    width: slice({ width: edges(px(24)) }),
    outset: slice({ outset: edges(px(8)) }),
    "slice-percent": slice({ slice: edges(percent(30)) }),
    ...Object.fromEntries(
      ["stretch", "repeat", "round", "space"].map((mode) => [
        `image-${mode}`,
        slice({
          source: checkerPaint,
          slice: edges(1),
          repeat: { x: mode, y: mode },
        }),
      ]),
    ),
  };
  for (const [name, borderImage] of Object.entries(frames))
    picture("borderImage", name, [
      div(
        {
          position: "absolute",
          top: "15px",
          left: "15px",
          width: "130px",
          height: "70px",
          borderWidth: "12px",
          borderStyle: "solid",
          borderColor: "#00aa00",
          background: "#eeeeee",
          borderImage,
        },
        "Ag",
      ),
    ]);

  // A mask border and a reflection: Chromium's `-webkit-mask-box-image` and
  // `-webkit-box-reflect`.
  const fadeOut = linear(180, [stop("#000000"), stop("#00000000")]);
  const nineMasks: Record<string, Json> = {
    gradient: slice({ source: fadeOut, slice: edges(percent(30)), fill: true }),
    picture: slice({ source: checkerPaint, slice: edges(1), fill: true }),
  };
  const reflections: Record<string, Json> = {
    below: { kind: "reflection", direction: "below", offset: px(4) },
    right: { kind: "reflection", direction: "right", offset: px(0) },
    "below-mask": {
      kind: "reflection",
      direction: "below",
      offset: px(6),
      mask: slice({
        source: fadeOut,
        slice: edges(0),
        width: edges(0),
        fill: true,
      }),
    },
  };
  const effectBox = (style: Style) => [
    div(
      {
        position: "absolute",
        top: "15px",
        left: "15px",
        width: "100px",
        height: "50px",
        borderWidth: "6px",
        borderStyle: "solid",
        borderColor: "#aa0000",
        background: "#ffcc00",
        ...style,
      },
      "Ag",
    ),
  ];
  for (const [name, maskBorder] of Object.entries(nineMasks))
    picture("maskBorder", name, effectBox({ maskBorder }));
  for (const [name, reflection] of Object.entries(reflections))
    picture("reflection", name, effectBox({ reflection }));

  const filters = (...operations: Json[]): Json => ({
    kind: "filters",
    operations,
  });
  const effects: Record<string, Json> = {
    none: filters(),
    blur: filters({ kind: "blur", radius: px(4) }),
    brightness: filters({ kind: "brightness", amount: 0.5 }),
    "brightness-up": filters({ kind: "brightness", amount: 1.6 }),
    contrast: filters({ kind: "contrast", amount: 0.4 }),
    grayscale: filters({ kind: "grayscale", amount: 1 }),
    "grayscale-half": filters({ kind: "grayscale", amount: 0.5 }),
    invert: filters({ kind: "invert", amount: 1 }),
    opacity: filters({ kind: "opacity", amount: 0.4 }),
    saturate: filters({ kind: "saturate", amount: 3 }),
    sepia: filters({ kind: "sepia", amount: 1 }),
    "hue-rotate": filters({ kind: "hueRotate", degrees: 90 }),
    "drop-shadow": filters({
      kind: "dropShadow",
      x: px(6),
      y: px(6),
      blur: px(3),
      color: "#0000ff80",
    }),
    "drop-shadow-currentcolor": filters({
      kind: "dropShadow",
      x: px(6),
      y: px(6),
      blur: px(0),
    }),
    "in-order": filters(
      { kind: "invert", amount: 1 },
      { kind: "brightness", amount: 0.5 },
    ),
  };
  for (const [name, filter] of Object.entries(effects))
    picture("filter", name, [
      div(
        {
          position: "absolute",
          top: "20px",
          left: "20px",
          display: "flex",
          width: "160px",
          filter,
        },
        [
          ...["#ff8000", "#4080c0"].map((background) =>
            div({ width: "40px", height: "70px", background }),
          ),
          div({ width: "80px", height: "70px" }, "Ag Moon"),
        ],
      ),
    ]);

  for (const [name, boxShadow] of Object.entries({
    blur: "6px 6px 10px #0000ff",
    "blur-spread": "0px 4px 12px 4px #00000080",
    "negative-spread": "0px 14px 6px -8px #000000",
    inset: "inset 6px 6px 0px #0000ff",
    "inset-blur": "inset 0px 0px 12px 2px #ff0000",
    several:
      "0px 1px 3px 0px #0000001a, 0px 1px 2px -1px #0000001a, inset 0px 0px 0px 2px #00aa00",
  }))
    for (const [corner, borderRadius] of [
      ["", "0px"],
      ["-rounded", "16px"],
    ])
      picture("boxShadow", `${name}${corner}`, [
        div({
          position: "absolute",
          top: "25px",
          left: "25px",
          width: "120px",
          height: "70px",
          borderWidth: "2px",
          borderStyle: "solid",
          borderColor: "#888888",
          background: "#ffffee",
          boxShadow,
          borderRadius,
        }),
      ]);

  const moves: Record<string, Json[]> = {
    skew: [{ skew: { x: 20, y: 0 } }],
    "skew-y": [{ skew: { x: 0, y: 10 } }],
    matrix: [{ matrix: { a: 0.9, b: 0.2, c: -0.3, d: 0.8, e: 12, f: 4 } }],
    "translate-percent": [{ translate: { x: percent(25), y: percent(-50) } }],
    flip: [{ scale: { x: -1, y: 1 } }],
    "rotate-90": [{ rotate: { degrees: 90 } }],
    "rotate-then-translate": [
      { rotate: { degrees: 30 } },
      { translate: { x: px(30), y: px(0) } },
    ],
    "translate-then-rotate": [
      { translate: { x: px(30), y: px(0) } },
      { rotate: { degrees: 30 } },
    ],
    "rotate-x": [{ rotate3d: { x: 1, y: 0, z: 0, degrees: 60 } }],
    "perspective-rotate-y": [
      { rotate3d: { x: 0, y: 1, z: 0, degrees: 50 } },
      { perspective: { distance: px(200) } },
    ],
  };
  for (const [name, transform] of Object.entries(moves))
    picture("transform", name, [
      div(
        {
          position: "absolute",
          top: "45px",
          left: "50px",
          width: "100px",
          height: "50px",
          borderWidth: "2px",
          borderStyle: "solid",
          background: "#ddddff",
          transform,
        },
        "Ag Moon",
      ),
    ]);
  // Selected text, as Chrome 161 draws a DOM `Range` over it: the line box high, as wide as
  // the selected advances and a space a wrap collapsed, the default highlight without a
  // `::selection` style.
  const paragraph = (style: Style = {}) =>
    div(
      {
        width: "120px",
        lineHeight: "40px",
        marginTop: "10px",
        marginStart: "10px",
        ...style,
      },
      "Hello world here and",
    );
  picture(
    "textSelection",
    "default",
    [paragraph()],
    {},
    selecting("root.0/text", 3, "root.0/text", 14),
  );
  picture(
    "textSelection",
    "colors",
    [selectionStyle(paragraph(), { background: "#ff0000", color: "#ffffff" })],
    {},
    selecting("root.0/text", 3, "root.0/text", 14),
  );
  // A `::selection` with only a colour leaves the highlight transparent.
  picture(
    "textSelection",
    "color-only",
    [selectionStyle(paragraph(), { color: "#ff0000" })],
    {},
    selecting("root.0/text", 0, "root.0/text", 20),
  );
  // From one text node into the text of a child, which takes the parent's highlight with
  // its own colour over it, and a selection that starts inside a two-byte character.
  picture(
    "textSelection",
    "across-nodes",
    [
      selectionStyle(
        div({ marginTop: "10px", marginStart: "10px", lineHeight: "30px" }, [
          run("Grüße "),
          selectionStyle(span({ color: "#008800" }, "über"), {
            color: "#ffff00",
          }),
          run(" Welt"),
        ]),
        { background: "#2040c0", color: "#ffffff" },
      ),
    ],
    {},
    // From after "Grü" (bytes: "ü" is two) to after " We".
    selecting("root.0.0/text", 4, "root.0.2/text", 3),
  );
  // The decorations and the shadow of selected text (CSS Pseudo 4 §4.2, §4.3): those of the
  // `::selection` style, the text's own decorations in the highlight's colour, and no shadow
  // of the text's own.
  const shadow = (x: number, color: string): Json => ({
    kind: "textShadows",
    layers: [{ x: px(x), y: px(x), blur: px(0), color }],
  });
  const word = (style: Style = {}) =>
    div(
      { marginTop: "10px", marginStart: "10px", lineHeight: "40px", ...style },
      "Hello world here",
    );
  const middle = selecting("root.0/text", 6, "root.0/text", 11);
  for (const [name, own, highlight] of [
    [
      "decoration",
      {},
      { textDecorationLine: "underline", textDecorationColor: "#ff0000" },
    ],
    ["shadow", {}, { textShadow: shadow(3, "#0000ff") }],
    [
      "own-shadow",
      { textShadow: shadow(3, "#00aa00") },
      { background: "#ffff00" },
    ],
    ["own-shadow-default", { textShadow: shadow(3, "#00aa00") }, {}],
    [
      "own-decoration",
      { textDecorationLine: "underline", textDecorationColor: "#ff0000" },
      { color: "#ffffff", background: "#000000" },
    ],
  ] as [string, Style, Style][])
    picture(
      "textSelection",
      name,
      [selectionStyle(word(own), highlight)],
      {},
      middle,
    );
  // Under group opacity the highlight and the selected glyphs fade with the group.
  picture(
    "textSelection",
    "in-opacity-group",
    [
      div({ opacity: 0.5 }, [
        selectionStyle(word(), { background: "#ff0000", color: "#ffffff" }),
      ]),
    ],
    {},
    selecting("root.0.0/text", 6, "root.0.0/text", 11),
  );
  // A baseline that `scale(2.5)` puts exactly halfway between two device rows.
  picture("transform", "scale-half-row", [
    div(
      {
        width: "28px",
        height: "21px",
        background: "#4080ff",
        color: "#ffffff",
        transformOriginX: "0px",
        transformOriginY: "0px",
        transform: [{ scale: { x: 2.5, y: 2.5 } }],
      },
      [span({}, "Fit")],
    ),
  ]);
  // Chrome moves glyphs to whole device rows and antialiases the edges of a box that a
  // transform moves by part of a pixel, alone and inside a faded group.
  const moved = (style: Style, ...children: SceneNode[]) =>
    div(
      {
        width: "110.4px",
        height: "50.3px",
        background: "#ffcc88",
        borderTopLeftRadius: "12px",
        transform: [{ translate: { x: px(10.5), y: px(5.5) } }],
        ...style,
      },
      children,
    );
  const label = () => span({}, "Rasters agree");
  picture("transform", "moved-by-half-a-pixel", [moved({}, label())]);
  picture("transform", "moved-by-half-a-pixel-clipped", [
    moved(
      { width: "70.4px", overflowX: "hidden", overflowY: "hidden" },
      label(),
    ),
  ]);
  picture("opacity", "moved-by-half-a-pixel", [
    moved(
      {
        opacity: 0.5,
        borderWidth: "3px",
        borderStyle: "solid",
        borderColor: "#0044aa",
      },
      label(),
    ),
  ]);
  picture("opacity", "holds-a-scaled-box", [
    div(
      { opacity: 0.5, width: "200px", height: "110px", background: "#eeeeee" },
      [moved({ transform: [{ scale: { x: 1.3, y: 1.3 } }] }, label())],
    ),
  ]);
  picture("position", "between-two-pixels", [
    div(
      {
        position: "absolute",
        left: "10.5px",
        top: "5.5px",
        width: "80px",
        height: "40px",
        background: "#ffcc88",
      },
      [label()],
    ),
  ]);
  // Light glyphs are drawn stronger than their coverage, dark ones a little weaker.
  picture("transform", "scaled-light-and-dark-text", [
    div(
      {
        width: "200px",
        height: "40px",
        background: "#000000",
        color: "#ffffff",
        transform: [{ scale: { x: 0.7, y: 0.7 } }],
      },
      [label()],
    ),
    div(
      {
        width: "200px",
        height: "40px",
        color: "#000000",
        transform: [{ scale: { x: 0.7, y: 0.7 } }],
      },
      [label()],
    ),
  ]);
  pictures(
    "transformOriginZ",
    ["0px", "40px", "-40px"],
    (style) => [
      div(
        {
          position: "absolute",
          top: "40px",
          left: "60px",
          width: "100px",
          height: "50px",
          background: "#8888ff",
          transform: [turn(0, 1, 60)],
          transformOriginX: "50%",
          transformOriginY: "50%",
          ...style,
        },
        "Ag",
      ),
    ],
    false,
  );

  // Motion Path 1.
  const along = (style: Style): SceneNode[] => [
    div(
      {
        position: "absolute",
        top: "20px",
        left: "20px",
        width: "180px",
        height: "100px",
        background: "#eeeeee",
      },
      [
        div(
          { width: "40px", height: "20px", background: "#ff8000", ...style },
          [div({ width: "10px", height: "20px", background: "#0000ff" })],
        ),
      ],
    ),
  ];
  const curve: Json = {
    kind: "clipShape",
    clips: [
      {
        shape: {
          path: {
            segments: [
              { kind: "move", x: 20, y: 80 },
              { kind: "cubic", x1: 40, y1: 0, x2: 120, y2: 0, x: 160, y: 80 },
            ],
          },
        },
      },
    ],
  };
  const ray = (more: Json): Json => ({
    kind: "clipShape",
    clips: [{ shape: { ray: { angle: 60, ...more } } }],
  });
  picture(
    "offsetPath",
    "none",
    along({ offsetPath: "none", offsetDistance: "50%" }),
  );
  picture(
    "offsetPath",
    "path",
    along({ offsetPath: curve, offsetDistance: "50%" }),
  );
  picture(
    "offsetPath",
    "ray",
    along({
      offsetPath: ray({ size: "closestSide", center: at(0.5, 0.5) }),
      offsetDistance: "80%",
    }),
  );
  picture(
    "offsetPath",
    "circle",
    along({
      offsetPath: {
        kind: "clipShape",
        clips: [
          { shape: { circle: { radius: px(40), center: at(0.5, 0.5) } } },
        ],
      },
      offsetDistance: "20%",
    }),
  );
  pictures(
    "offsetDistance",
    ["0px", "40px", "25%", "100%"],
    (style) => along({ offsetPath: curve, ...style }),
    false,
  );
  pictures(
    "offsetRotateMode",
    ["auto", "reverse", "fixed"],
    (style) => along({ offsetPath: curve, offsetDistance: "15%", ...style }),
    false,
  );
  pictures(
    "offsetRotateAngle",
    [0, 30, -45],
    (style) => along({ offsetPath: curve, offsetDistance: "15%", ...style }),
    false,
  );
  pictures(
    "offsetAnchorX",
    ["auto", "0%", "100%", "10px"],
    (style) =>
      along({
        offsetPath: curve,
        offsetDistance: "15%",
        ...(style.offsetAnchorX === "auto" ? {} : { offsetAnchorY: "50%" }),
        ...style,
      }),
    false,
  );
  pictures(
    "offsetPositionX",
    ["normal", "0%", "100%", "30px"],
    (style) =>
      along({
        offsetPath: ray({ size: "closestSide" }),
        offsetDistance: "10px",
        ...(style.offsetPositionX === "normal"
          ? {}
          : { offsetPositionY: "50%" }),
        ...style,
      }),
    false,
  );

  const path: Json = {
    kind: "clipShape",
    clips: [
      {
        shape: {
          path: {
            fillRule: "evenodd",
            segments: [
              { kind: "move", x: 10, y: 10 },
              { kind: "line", x: 110, y: 10 },
              { kind: "quadratic", x1: 150, y1: 45, x: 110, y: 80 },
              { kind: "line", x: 10, y: 80 },
              { kind: "close" },
              { kind: "move", x: 40, y: 30 },
              { kind: "line", x: 80, y: 30 },
              { kind: "line", x: 60, y: 60 },
              { kind: "close" },
            ],
          },
        },
      },
    ],
  };
  picture("clipShape", "path", [
    div(
      {
        width: "160px",
        height: "90px",
        background: "#4080ff",
        clipShape: path,
      },
      "Ag Moon",
    ),
  ]);
}

// ---- Text paint and size ---------------------------------------------------------------

{
  const big = (style: Style) => [
    div(
      { fontSize: "48px", fontWeight: 700, color: "#ff8000", ...style },
      "Ag Moon",
    ),
  ];
  pictures("textFillColor", ["currentcolor", "#0000ff", "#0000ff40"], big);
  pictures("textStrokeWidth", ["0px", "1px", "4px", "0.1em"], (style) =>
    big({ textStrokeColor: "#0000aa", ...style }),
  );
  pictures(
    "textStrokeColor",
    ["currentcolor", "#0000ff", "#0000ff80"],
    (style) =>
      big({ textStrokeWidth: "3px", textFillColor: "#ffffff", ...style }),
  );
  pictures(
    "glyphSmoothing",
    ["auto", "none", "grayscale", "subpixel"],
    (style) => [
      div(style, "Ag Moon small text"),
      div(
        { background: "#222222", color: "#eeeeee", ...style },
        "Ag Moon small text",
      ),
    ],
  );
  pictures("textMask", ["none", "disc", "circle", "square"], (style) => [
    div({ ...style }, "Ag Moon"),
    el("input", { width: "120px", ...style }, [], {
      type: "text",
      value: "secret",
    }),
  ]);
  for (const metric of [
    "ex-height",
    "cap-height",
    "ch-width",
    "ic-width",
    "ic-height",
  ])
    picture("fontSizeAdjustMetric", metric, [
      div(
        {
          fontSizeAdjust: 0.7,
          fontSizeAdjustMetric: metric,
          background: "#eeeeee",
        },
        "Ag Moon",
      ),
    ]);
  pictures("fontSizeAdjust", ["none", "from-font", 0.4, 0.7], (style) => [
    div({ background: "#eeeeee", ...style }, "Ag Moon"),
    div(
      { fontFamily: "Times New Roman", background: "#ddddff", ...style },
      "Ag Moon",
    ),
  ]);
  const underlined = (style: Style) => [
    div(
      {
        marginStart: "20px",
        fontSize: "30px",
        textDecorationLine: "underline",
        textDecorationThickness: "3px",
        ...style,
      },
      [run("Ag Moon")],
    ),
  ];
  for (const side of ["Start", "End"])
    pictures(
      `textDecorationInset${side}`,
      ["0px", "10px", "-10px", "auto"],
      (style) =>
        // The keyword is the value of the whole property, so both ends carry it.
        underlined(
          style[`textDecorationInset${side}`] === "auto"
            ? {
                textDecorationInsetStart: "auto",
                textDecorationInsetEnd: "auto",
              }
            : style,
        ),
      false,
    );

  const clipped = (style: Style) => [
    div(
      {
        position: "absolute",
        top: "30px",
        left: "30px",
        width: "90px",
        height: "50px",
        paddingTop: "10px",
        paddingStart: "10px",
        borderWidth: "8px",
        borderStyle: "solid",
        borderColor: "#8888cc80",
        overflowX: "clip",
        overflowY: "clip",
        ...style,
      },
      [
        div({
          width: "200px",
          height: "100px",
          marginTop: "-40px",
          marginStart: "-40px",
          background: "#ff800080",
        }),
      ],
    ),
  ];
  pictures(
    "overflowClipBox",
    ["padding-box", "content-box", "border-box"],
    clipped,
    false,
  );
  // `flow-root` keeps the margin of its first child inside.
  pictures(
    "display",
    ["flow-root", "block"],
    (style) => [
      div({ width: "120px", background: "#40c0ff", ...style }, [
        div({
          width: "60px",
          height: "30px",
          marginTop: "20px",
          background: "#ff8000",
        }),
      ]),
    ],
    false,
  );
  pictures("overflowClipMargin", ["0px", "10px", "1em"], clipped, false);
  picture(
    "overflowClipMargin",
    "from-the-content-box",
    clipped({ overflowClipBox: "content-box", overflowClipMargin: "6px" }),
  );

  // The language chooses the font that stands in for the missing Chinese characters.
  pictures("contentLanguage", ['"ja"', '"zh-Hans"', '"ko"'], (style) => [
    div({ fontSize: "48px", ...style }, "直骨"),
  ]);

  // Drawings: a canvas bitmap of 200 by 120 pixels, in a box of its size and in a smaller one.
  const canvas = (
    commands: Json[],
    box = { width: "200px", height: "120px" },
  ): SceneNode => ({
    ...el("canvas", { display: "block", ...box }, undefined, {
      width: "200",
      height: "120",
    }),
    drawing: { source: "canvas-2d", width: 200, height: 120, commands },
  });
  for (const [name, commands] of drawingPictures)
    picture("drawing", name, [canvas(commands)]);
  const star =
    drawingPictures.find(([name]) => name === "fill-nonzero")?.[1] ?? [];
  picture("drawing", "scaled-bitmap", [
    canvas(star, { width: "100px", height: "60px" }),
  ]);
}

// ---- Fragmentation, float shapes and generated boxes ----------------------------------

{
  const block = (index: number, style: Style = {}) =>
    div({
      height: `${20 + 10 * (index % 3)}px`,
      background: ["#d04040", "#40a040", "#4060d0"][index % 3],
      ...style,
    });
  const columns = (style: Style, content: SceneNode[]) => [
    div(
      { width: "220px", columnCount: 2, columnGap: "20px", ...style },
      content,
    ),
  ];
  const six = [0, 1, 2, 3, 4, 5].map((index) => block(index));
  picture("columnCount", "2-blocks", columns({}, six));
  picture(
    "columnDividerStyle",
    "solid-blocks",
    columns(
      {
        columnDividerWidth: "4px",
        columnDividerStyle: "solid",
        columnDividerColor: "#ff0000",
      },
      six,
    ),
  );
  picture(
    "breakBefore",
    "column-margin",
    columns({}, [
      block(0),
      block(1, { breakBefore: "column", marginTop: "16px" }),
      block(2),
    ]),
  );
  picture(
    "columnSpan",
    "all-blocks",
    columns({}, [
      block(0),
      div({ height: "10px", background: "#000000", columnSpan: "all" }),
      block(1),
      block(2),
    ]),
  );
  picture(
    "columnCount",
    "2-text",
    columns({ fontSize: "16px" }, [
      el(
        "p",
        { marginTop: "0px", marginBottom: "0px" },
        Array(16).fill("aaa").join(" "),
      ),
    ]),
  );
  // A background runs on from column to column, also seen through the text.
  const lines = (count: number) => Array(count).fill("aaa").join(" ");
  picture(
    "fillLayers",
    "gradient-columns",
    columns({ columnCount: 3, fontSize: "16px" }, [
      el(
        "p",
        {
          marginTop: "0px",
          fillLayers: fill(gradient(180, "#ff0000", "#0000ff")),
        },
        lines(28),
      ),
    ]),
  );
  picture(
    "backgroundClip",
    "text-columns",
    columns({ fontSize: "24px" }, [
      el(
        "p",
        {
          marginTop: "0px",
          fillLayers: fill(gradient(180, "#ff0000", "#0000ff")),
          backgroundClip: "text",
          color: "#00000000",
        },
        lines(10),
      ),
    ]),
  );
  picture("boxDecorationBreak", "clone-start-edges", [
    div({ width: "120px", fontSize: "16px" }, [
      span(
        {
          boxDecorationBreak: "clone",
          borderTopWidth: "2px",
          borderTopStyle: "solid",
          borderTopColor: "#000000",
          borderLeftWidth: "2px",
          borderLeftStyle: "solid",
          borderLeftColor: "#000000",
          paddingStart: "6px",
          background: "#ffe080",
        },
        "clone ".repeat(8).trim(),
      ),
    ]),
  ]);

  const circle = (radius: number, referenceBox?: string): Json => ({
    kind: "clipShape",
    clips: [
      {
        shape: { circle: { radius: { value: radius, unit: "percent" } } },
        ...(referenceBox ? { referenceBox } : {}),
      },
    ],
  });
  const ellipse: Json = {
    kind: "clipShape",
    clips: [
      {
        shape: {
          ellipse: {
            radiusX: { value: 30, unit: "px" },
            radiusY: { value: 50, unit: "percent" },
          },
        },
      },
    ],
  };
  const inset: Json = {
    kind: "clipShape",
    clips: [
      {
        shape: {
          inset: {
            top: { value: 10, unit: "px" },
            right: { value: 30, unit: "px" },
            bottom: { value: 10, unit: "px" },
            left: { value: 0, unit: "px" },
          },
        },
      },
    ],
  };
  const floated = (style: Style) => [
    div({ width: "220px", fontSize: "16px" }, [
      div({
        float: "left",
        width: "90px",
        height: "90px",
        background: "#c0d0ff",
        ...style,
      }),
      el("p", { marginTop: "0px" }, Array(40).fill("aa").join(" ")),
    ]),
  ];
  for (const [name, shape] of [
    ["none", "none"],
    ["circle", circle(50)],
    ["circle-content-box", circle(50, "contentBox")],
    ["ellipse", ellipse],
    ["inset", inset],
  ] as const)
    picture("wrapShape", name, floated({ wrapShape: shape }));
  pictures(
    "wrapShapeMargin",
    ["0px", "10px", "10%"],
    (style) => floated({ wrapShape: circle(40), ...style }),
    false,
  );

  // A drop cap and a first line from `::first-letter` and `::first-line` rules.
  const text = `Hello ${Array(24).fill("aa").join(" ")}`;
  picture("float", "first-letter", [
    div({ width: "220px", fontSize: "16px" }, [
      {
        ...el("p", { marginTop: "0px" }, text),
        generatedBoxes: {
          firstLetter: el("dui:first-letter", {
            fontSize: "48px",
            float: "left",
            color: "#c02020",
          }),
        },
      },
    ]),
  ]);
  // Drop caps from `::first-letter { initial-letter: <size> <sink> }`.
  const dropCap = (style: Style) => [
    div({ width: "220px", fontSize: "16px" }, [
      {
        ...el("p", { marginTop: "0px" }, text),
        generatedBoxes: {
          firstLetter: el("dui:first-letter", { color: "#c02020", ...style }),
        },
      },
    ]),
  ];
  picture(
    "initialLetterSize",
    "normal",
    dropCap({ initialLetterSize: "normal" }),
  );
  picture("initialLetterSize", "3", dropCap({ initialLetterSize: 3 }));
  picture("initialLetterSize", "2.5", dropCap({ initialLetterSize: 2.5 }));
  picture(
    "initialLetterSink",
    "2",
    dropCap({ initialLetterSize: 3, initialLetterSink: 2 }),
  );
  picture("color", "first-line", [
    div({ width: "220px", fontSize: "16px" }, [
      {
        ...el("p", { marginTop: "0px" }, text),
        generatedBoxes: {
          firstLine: el("dui:first-line", { color: "#c02020" }),
        },
      },
    ]),
  ]);
  // The first line can be in a nested block, before a block sibling or in a list item.
  const firstLine = (children: SceneNode[], own?: string) => [
    div({ width: "220px", fontSize: "16px" }, [
      {
        ...div({}, own),
        children,
        generatedBoxes: {
          firstLine: el("dui:first-line", { color: "#c02020" }),
        },
      },
    ]),
  ];
  picture(
    "color",
    "first-line-nested",
    firstLine([el("p", { marginTop: "0px" }, text)]),
  );
  // Text of its own before a block: the reference page must not give it an element.
  picture(
    "color",
    "first-line-before-block",
    firstLine([el("p", { marginTop: "0px" }, "second")], "Hello aa aa"),
  );
  picture(
    "color",
    "first-line-list-item",
    firstLine([
      el("ul", { marginTop: "0px", fontFamily: "Arial" }, [el("li", {}, text)]),
    ]),
  );
  picture("verticalAlign", "before-image", [
    div({ width: "220px", fontSize: "16px" }, [
      {
        ...div({}, "after"),
        generatedBoxes: {
          before: el("dui:before", {}, [
            el("img", { width: "20px", height: "16px" }, [], {
              src: CHECKER,
              assetSrc: CHECKER,
              alt: "",
              intrinsicWidth: 5,
              intrinsicHeight: 4,
            }),
            run(" x "),
          ]),
        },
      },
    ]),
  ]);
}

{
  // The content list of a flex or grid `::before` box is one anonymous item.
  const dot = () =>
    el("img", {}, [], {
      src: RED_SVG,
      assetSrc: RED_SVG,
      alt: "",
      intrinsicWidth: 20,
      intrinsicHeight: 10,
    });
  const generated = (name: string, style: Style, content: () => SceneNode[]) =>
    picture("display", `before-${name}`, [
      {
        ...div({ width: "220px", fontSize: "16px", background: "#ddddff" }),
        generatedBoxes: { before: el("dui:before", style, content()) },
      },
    ]);
  generated("flex-column", { display: "flex", direction: "column" }, () => [
    dot(),
    run("x"),
  ]);
  generated(
    "flex-between",
    { display: "flex", justifyContent: "spaceBetween" },
    () => [run("x"), dot()],
  );
  generated("flex-tall", { display: "flex", height: "40px" }, () => [dot()]);
  generated("grid-tall", { display: "grid", height: "40px" }, () => [dot()]);
}

{
  // A 20x10 image of four coloured quarters, so a crop shows which part it keeps.
  const quarters = png(20, 10, (x, y) =>
    x < 10
      ? y < 5
        ? [220, 0, 0]
        : [0, 160, 0]
      : y < 5
        ? [0, 0, 220]
        : [240, 180, 0],
  );
  const quartersHash = createHash("sha256").update(quarters).digest("hex");
  const QUARTERS = `asset-${quartersHash}.png`;
  files.set(QUARTERS, quarters);
  const length = (value: number, unit = "px") => ({ value, unit });
  const zero = length(0);
  const shape = (shape: Json): Json => ({
    kind: "clipShape",
    clips: [{ shape }],
  });
  const cropped = (style: Style) => [
    el("img", { display: "block", ...style }, [], {
      src: QUARTERS,
      assetSrc: QUARTERS,
      alt: "",
      intrinsicWidth: 20,
      intrinsicHeight: 10,
    }),
  ];
  for (const [name, crop, size] of [
    ["none", "none", { width: "160px" }],
    [
      "inset",
      shape({
        inset: {
          top: zero,
          right: length(50, "percent"),
          bottom: zero,
          left: zero,
        },
      }),
      { width: "80px" },
    ],
    [
      "xywh",
      shape({
        xywh: {
          x: length(5),
          y: length(2),
          width: length(10),
          height: length(6),
        },
      }),
      { width: "100px" },
    ],
    [
      "rect",
      shape({
        rect: {
          top: length(5),
          right: length(20),
          bottom: length(10),
          left: length(10),
        },
      }),
      { width: "100px" },
    ],
    [
      "inset-contain",
      shape({
        inset: {
          top: zero,
          right: zero,
          bottom: zero,
          left: length(50, "percent"),
        },
      }),
      {
        display: "inline-block",
        verticalAlign: "top",
        width: "160px",
        height: "80px",
        replacedContentFit: "contain",
        background: "#dddddd",
      },
    ],
  ] as const)
    picture("imageCrop", name, cropped({ imageCrop: crop, ...size }));
  for (const [name, resolution] of [
    ["1", 1],
    ["2", 2],
    ["0.5", 0.5],
  ] as const)
    picture("imageResolution", name, cropped({ imageResolution: resolution }));
  // Paint over a box's content: the text, an inner positioned box and the border all lie
  // under it; a later positioned sibling lies over it.
  const veil = (...layers: Json[]): Json => ({ kind: "fillLayers", layers });
  const half = { kind: "solid", color: "#0000ff80" };
  const covered = (style: Style, later = false) => [
    div(
      {
        width: "120px",
        height: "50px",
        paddingTop: "8px",
        paddingEnd: "8px",
        paddingBottom: "8px",
        paddingStart: "8px",
        borderWidth: "4px",
        borderStyle: "solid",
        borderColor: "#333333",
        borderRadius: "10px",
        background: "#ffe0a0",
        fontFamily: "monospace",
        fontSize: "10px",
        lineHeight: "12px",
        letterSpacing: "-0.822px",
        ...style,
      },
      [
        run("Ag Ag"),
        div({
          position: "relative",
          left: "30px",
          width: "40px",
          height: "20px",
          background: "#00a000",
        }),
      ],
    ),
    ...(later
      ? [
          div({
            position: "relative",
            top: "-40px",
            left: "60px",
            width: "40px",
            height: "20px",
            background: "#d00000",
          }),
        ]
      : []),
  ];
  for (const [name, style, later] of [
    ["none", { foregroundLayers: "none" }, false],
    ["solid", { foregroundLayers: veil({ paint: half }) }, false],
    [
      "content-box",
      {
        foregroundLayers: veil({
          paint: {
            kind: "linearGradient",
            angle: 90,
            stops: [{ color: "#ff000080" }, { color: "#0000ff80" }],
          },
          origin: "contentBox",
          clip: "paddingBox",
        }),
      },
      false,
    ],
    [
      "image",
      {
        foregroundLayers: veil({
          paint: checkerPaint,
          size: { kind: "contain" },
        }),
      },
      false,
    ],
    ["later", { foregroundLayers: veil({ paint: half }) }, true],
  ] as const)
    picture("foregroundLayers", name, covered(style, later));
  // Free outlines that the border, background and shadow follow (CSS Borders 4
  // border-shape). The box keeps its layout; its text is not clipped.
  const pc = (value: number) => length(value, "percent");
  const corners = (radius: number) => {
    const corner = { x: length(radius), y: length(radius) };
    return {
      topLeft: corner,
      topRight: corner,
      bottomRight: corner,
      bottomLeft: corner,
    };
  };
  const outline = (...clips: Json[]): Json => ({ kind: "clipShape", clips });
  const shaped = (style: Style) => [
    div(
      {
        marginTop: "24px",
        marginStart: "24px",
        width: "80px",
        height: "40px",
        background: "#ffe0a0",
        borderWidth: "6px",
        borderStyle: "solid",
        borderColor: "#0000c0",
        ...style,
      },
      [],
    ),
  ];
  for (const [name, style] of [
    ["none", { boxShape: "none" }],
    [
      "circle",
      { boxShape: outline({ shape: { circle: { radius: pc(50) } } }) },
    ],
    [
      "two-insets",
      {
        boxShape: outline(
          {
            shape: {
              inset: {
                top: zero,
                right: zero,
                bottom: zero,
                left: zero,
                round: corners(20),
              },
            },
          },
          {
            shape: {
              inset: {
                top: length(10),
                right: length(10),
                bottom: length(10),
                left: length(10),
                round: corners(10),
              },
            },
          },
        ),
      },
    ],
    [
      "polygon",
      {
        boxShape: outline({
          shape: {
            polygon: {
              points: [
                { x: zero, y: zero },
                { x: pc(100), y: pc(50) },
                { x: zero, y: pc(100) },
              ],
            },
          },
        }),
      },
    ],
    [
      "content-box",
      {
        boxShape: outline(
          {
            shape: {
              inset: {
                top: length(-4),
                right: length(-4),
                bottom: length(-4),
                left: length(-4),
              },
            },
            referenceBox: "contentBox",
          },
          {
            shape: {
              inset: { top: zero, right: zero, bottom: zero, left: zero },
            },
            referenceBox: "contentBox",
          },
        ),
        paddingTop: "5px",
        paddingBottom: "5px",
        paddingStart: "5px",
        paddingEnd: "5px",
      },
    ],
    [
      "shadow",
      {
        boxShape: outline({
          shape: { ellipse: { radiusX: pc(50), radiusY: pc(50) } },
        }),
        boxShadow: "3px 3px 0px 2px #ff0000",
      },
    ],
  ] as const)
    picture("boxShape", name, shaped(style));
  // A 12x12 image cut 3 pixels in: red corners, green-then-blue edges and a yellow-then-
  // magenta middle, so stretching and tiling show which part goes where.
  const nine = png(12, 12, (x, y) => {
    const edgeX = x < 3 || x > 8;
    const edgeY = y < 3 || y > 8;
    if (edgeX && edgeY) return [220, 0, 0];
    if (edgeY) return x < 6 ? [0, 160, 0] : [0, 0, 220];
    if (edgeX) return y < 6 ? [0, 160, 0] : [0, 0, 220];
    return x < 6 ? [240, 180, 0] : [200, 0, 200];
  });
  const NINE = `asset-${createHash("sha256").update(nine).digest("hex")}.png`;
  files.set(NINE, nine);
  const cut = (slice: Json | number, x: string, y = x) => ({
    kind: "imageSlice",
    slice: { top: slice, right: slice, bottom: slice, left: slice },
    repeat: { x, y },
  });
  for (const [name, slice, style] of [
    ["none", "none", {}],
    ["stretch", cut(3, "stretch"), {}],
    ["repeat", cut(3, "repeat"), {}],
    ["round", cut(3, "round"), {}],
    ["space", cut(3, "space"), {}],
    ["percent", cut(length(25, "percent"), "repeat", "stretch"), {}],
    ["small", cut(3, "stretch"), { width: "4px", height: "40px" }],
  ] as const)
    picture("imageSlice", name, [
      el(
        "img",
        {
          display: "block",
          width: "62px",
          height: "41px",
          imageSlice: slice,
          ...style,
        },
        [],
        {
          src: NINE,
          assetSrc: NINE,
          alt: "",
          intrinsicWidth: 12,
          intrinsicHeight: 12,
        },
      ),
    ]);
}

// ---- Icons -----------------------------------------------------------------------------

{
  const font = (name: string): string => {
    const bytes = readFileSync(
      resolve(adapterRoot, "fixtures/icon-fonts", name),
    );
    const extension = name.split(".").at(-1);
    const asset = `asset-${createHash("sha256").update(bytes).digest("hex")}.${extension}`;
    files.set(asset, bytes);
    return asset;
  };
  const plain = font("material-icons.ttf");
  const variable = font("material-symbols.ttf");
  const icon = (symbol: Json, style: Style): SceneNode => ({
    ...el("Icon", style),
    symbol,
  });
  const glyph = (
    set: string,
    name: string,
    asset: string,
    code: number,
  ): Json => ({
    set,
    name,
    glyph: { character: String.fromCodePoint(code), families: [], asset },
  });
  const home = glyph("material-icons", "home", plain, 0xe88a);
  const symbol = glyph("material-symbols", "favorite", variable, 0xe87d);
  // Half of it at the 0.3 of the two-tone icons, and a ring by the even-odd rule.
  const drawing: Json = {
    set: "custom",
    name: "target",
    drawing: {
      width: 24,
      height: 24,
      paths: [
        { data: "M2 2H22V22H2ZM6 6V18H18V6Z", evenOdd: true },
        { data: "M12 6H18V18H12Z", opacity: 0.3 },
      ],
    },
  };
  const row = (...children: SceneNode[]) => [
    div({ display: "flex", color: "#0040c0" }, children),
  ];
  picture(
    "symbol",
    "glyph",
    row(
      icon(home, { fontSize: "24px" }),
      icon(home, { fontSize: "48px" }),
      icon(home, {
        fontSize: "40px",
        width: "80px",
        height: "64px",
        background: "#eeeeee",
      }),
      icon(home, { fontSize: "24px", color: "#ff000080" }),
    ),
  );
  const axes = (...values: [string, number][]): Json => ({
    kind: "fontVariationAxes",
    axes: values.map(([tag, amount]) => ({
      tag,
      value: amount,
      origin: "explicit",
    })),
  });
  picture(
    "symbol",
    "axes",
    row(
      icon(symbol, { fontSize: "48px" }),
      icon(symbol, { fontSize: "48px", fontVariationAxes: axes(["FILL", 1]) }),
      icon(symbol, {
        fontSize: "48px",
        fontVariationAxes: axes(["opsz", 48], ["wght", 700]),
      }),
      icon(symbol, {
        fontSize: "48px",
        fontVariationAxes: axes(["GRAD", 200]),
      }),
      icon(symbol, { fontSize: "40px", fontWeight: 200 }),
    ),
  );
  picture(
    "symbol",
    "drawing",
    row(
      icon(drawing, { fontSize: "24px" }),
      icon(drawing, { fontSize: "48px", color: "#ff8000" }),
      icon(drawing, {
        fontSize: "24px",
        width: "60px",
        height: "72px",
        background: "#eeeeee",
      }),
      icon(drawing, {
        width: "60px",
        height: "72px",
        replacedContentFit: "contain",
      }),
    ),
  );
  picture("symbol", "wide-drawing-in-text", [
    div({ lineHeight: "40px" }, [
      run("One "),
      icon(
        { ...drawing, drawing: { ...drawing.drawing, width: 48 } },
        { fontSize: "20px" },
      ),
      run(" six"),
    ]),
  ]);
}

scrollAnchorPictures({ pictures, div });
boxPathPictures({ pictures, div });
verticalPictures({
  picture,
  div,
  el,
  image: {
    src: CHECKER,
    assetSrc: CHECKER,
    alt: "",
    intrinsicWidth: 5,
    intrinsicHeight: 4,
  },
});
{
  const colors = png(12, 8, (x, y) => [x * 23, y * 36, (x + y) % 2 ? 255 : 40]);
  const tile = `asset-${createHash("sha256").update(colors).digest("hex")}.png`;
  files.set(tile, colors);
  drawnPictures({ picture, div, tile });
}
painterPictures(
  { picture, div, span },
  {
    width: "80px",
    height: "50px",
    background: "#ddddff",
    borderWidth: "6px",
    borderStyle: "solid",
    borderColor: "#0000c0",
    boxShape: {
      kind: "clipShape",
      clips: [
        { shape: { circle: { radius: { value: 50, unit: "percent" } } } },
      ],
    },
    shadowX: "4px",
    shadowY: "4px",
    shadowBlur: "6px",
    shadowColor: "#00000080",
  },
  {
    width: "120px",
    height: "70px",
    background: "#2050d0",
    overflowX: "hidden",
    overflowY: "hidden",
    edgeCutoutEdge: "top",
    edgeCutoutRadius: "16px",
    edgeCutoutMargin: "4px",
    edgeCutoutFilletRadius: "8px",
  },
);
lineStrutPictures({ pictures, div });
for (const [property, name, style] of lengthSumPictures)
  picture(property, name, [div(style)]);
for (const [name, holder, items, content] of ratioLimitPictures) {
  const colors = ["#dd4444", "#44aa44", "#4466dd"];
  const boxes = items.map((item, at) =>
    div(
      { background: colors[at], ...item },
      content.map((style) => div(style)),
    ),
  );
  picture("aspectRatio", name, [
    div(
      { width: "240px", height: "160px", background: "#dddddd", ...holder },
      boxes,
    ),
  ]);
}
for (const [property, name, style] of trackSumPictures) {
  const items = ["#dd4444", "#44aa44", "#4466dd", "#ddaa22"].map(
    (background, at) =>
      div({ background }, [
        div({ width: `${26 + 9 * at}px`, height: `${14 + 8 * at}px` }),
      ]),
  );
  picture(property, name, [
    div({ display: "grid", background: "#dddddd", ...style }, items),
  ]);
}

const dir = resolve(adapterRoot, "fixtures/pictures");
const check = process.argv.includes("--check");
mkdirSync(dir, { recursive: true });
const stale: string[] = readdirSync(dir).filter((name) => !files.has(name));
if (!check) for (const name of stale) rmSync(resolve(dir, name));
for (const [name, content] of files) {
  const path = resolve(dir, name);
  let old: Buffer | undefined;
  try {
    old = readFileSync(path);
  } catch {
    // A new picture.
  }
  if (old?.equals(Buffer.from(content))) continue;
  if (check) stale.push(name);
  else writeFileSync(path, content);
}
if (check && stale.length) {
  console.error(
    `fixtures/pictures is out of date (npm run pictures): ${stale.join(", ")}`,
  );
  process.exit(1);
}
console.log(`${files.size} files in fixtures/pictures`);
