import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { deflateSync } from "node:zlib";
import { repoRoot, type Json } from "../cells.js";
import { baseModel, type CellFont, type SceneDecl, type SceneNode } from "../fixturelib.js";

export type Style = Record<string, Json | string | number>;
export type Content = string | SceneNode[] | undefined;

export const files = new Map<string, string | Buffer>();
export const known = new Set<string>(
  JSON.parse(readFileSync(resolve(repoRoot, "schemas/source-model.v1.schema.json"), "utf8")).$defs
    .styleProperty.enum,
);

/** `12px`, `50%`, `#0080ff`, a number, a list of transforms, or else a keyword. */
export function value(input: Json | string | number): Json {
  if (typeof input === "number") return { kind: "number", value: input };
  if (Array.isArray(input)) return { kind: "transforms", operations: input };
  if (typeof input === "object") return input;
  if (/^#[0-9a-f]{6}([0-9a-f]{2})?$/.test(input)) return { kind: "color", value: input };
  const length = input.match(/^(-?[\d.]+)(%|[a-z]+)$/);
  if (length)
    return {
      kind: "length",
      value: Number(length[1]),
      unit: length[2] === "%" ? "percent" : length[2],
    };
  return { kind: "keyword", value: input };
}

export const px = (amount: number): Json => ({ value: amount, unit: "px" });
export const turn = (x: number, y: number, degrees: number): Json => ({
  rotate3d: { x, y, z: 0, degrees },
});

export const sides = (name: string, [top, end, bottom, start]: number[]): Style => ({
  [`${name}Top`]: `${top}px`,
  [`${name}End`]: `${end}px`,
  [`${name}Bottom`]: `${bottom}px`,
  [`${name}Start`]: `${start}px`,
});

/** The box that Chrome's own style sheet gives a control, as extraction writes it. */
export function controlStyle(tag: string, type: string): Style {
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
  if (tag === "progress") return { boxSizing: "border-box", verticalAlign: "-0.2em" };
  if (tag !== "input") return {};
  if (type === "checkbox") return { ...sides("margin", [3, 3, 3, 4]), boxSizing: "border-box" };
  if (type === "radio") return { ...sides("margin", [3, 3, 0, 5]), boxSizing: "border-box" };
  if (type === "range") return sides("margin", [2, 2, 2, 2]);
  return { ...line, ...sides("padding", [1, 2, 1, 2]), background: "#ffffff" };
}

export function el(tag: string, style: Style = {}, content?: Content, props?: Json): SceneNode {
  for (const property of Object.keys(style))
    if (!known.has(property)) throw new Error(`the model has no property ${property}`);
  // Extraction writes the display of a control, which is not the initial one.
  if (["input", "button", "progress"].includes(tag)) style = { display: "inline-block", ...style };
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
    ...(typeof content === "string" ? { text: content } : { children: content ?? [] }),
  };
}

export const div = (style: Style = {}, content?: Content, props?: Json) =>
  el("div", style, content, props);
export const span = (style: Style = {}, content?: Content) => el("span", style, content);
/** Text between inline elements. */
export const run = (text: string) => el("span", {}, text);
export const svg = (children: SceneNode[], props: Json = {}) =>
  el("svg", { display: "block", width: "200px", height: "140px" }, children, {
    width: "200",
    height: "140",
    ...props,
  });

/** Generated boxes are named after their element and pseudo-element, their content below. */
export const PSEUDO: Record<string, string> = {
  before: "before",
  after: "after",
  firstLetter: "first-letter",
  firstLine: "first-line",
};

export function number(node: SceneNode, id: string): void {
  node.id = id;
  node.children?.forEach((child, index) => number(child, `${id}.${index}`));
  for (const [side, box] of Object.entries(node.generatedBoxes ?? {})) {
    box.id = `${id}::${PSEUDO[side]}`;
    box.children?.forEach((child, index) => number(child, `${box.id}/${index}`));
  }
}

/** One model. The page is 240x160 with 20px text, so that every scene fits. `fonts` are the
 * test fonts it draws with. */
export function picture(
  property: string,
  name: string,
  children: SceneNode[],
  root: Style = {},
  state: Json = {},
  fonts?: CellFont[],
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
  scene.fonts = fonts;
  const file = `style.${property}--${name.replaceAll(" ", "-").replaceAll('"', "")}.json`;
  if (files.has(file)) throw new Error(`two pictures are called ${file}`);
  files.set(file, `${JSON.stringify({ ...baseModel(scene), ...state }, null, 1)}\n`);
}

/** `node` with a `::selection` style: declarations whose condition is the highlight. */
export function selectionStyle(node: SceneNode, style: Style): SceneNode {
  for (const property of Object.keys(style))
    if (!known.has(property)) throw new Error(`the model has no property ${property}`);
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
export const selecting = (from: string, start: number, to: string, end: number): Json => ({
  textSelection: {
    start: { node: from, offset: start },
    end: { node: to, offset: end },
  },
});

/** The same scene once for each value, and once with the last value coming from the parent. */
export function pictures(
  property: string,
  values: (string | number | [name: string, value: Json | string | number])[],
  scene: (style: Style) => SceneNode[],
  inherit = true,
): void {
  const named = values.map((entry): [string, Json | string | number] =>
    Array.isArray(entry) ? entry : [String(entry), entry],
  );
  for (const [name, entry] of named) picture(property, name, scene({ [property]: entry }));
  const last = named.at(-1);
  if (inherit && last)
    picture(property, "inherit", [div({ [property]: last[1] }, scene({ [property]: "inherit" }))]);
}

/** An opaque RGB picture as PNG bytes, stored without compression so that they never change.
 * `exif` is the `Orientation` tag (0x0112) of its Exif data. */
export function png(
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
      for (let bit = 0; bit < 8; bit += 1) sum = (sum >>> 1) ^ (sum & 1 ? 0xedb88320 : 0);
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
            Buffer.from(`4d4d002a0000000800010112000300000001000${exif}000000000000`, "hex"),
          ),
        ]
      : []),
    chunk("IDAT", deflateSync(Buffer.from(rows), { level: 0 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

export const checker = png(5, 4, (x, y) => ((x + y) % 2 ? [255, 160, 0] : [0, 40, 160]));
export const checkerHash = createHash("sha256").update(checker).digest("hex");
export const CHECKER = `asset-${checkerHash}.png`;
files.set(CHECKER, checker);
export const checkerPaint = {
  kind: "image",
  reference: {
    kind: "asset",
    asset: CHECKER,
    sha256: checkerHash,
    bytes: checker.length,
  },
};
export const gradient = (angle: number, ...colors: string[]): Json => ({
  kind: "linearGradient",
  angle,
  stops: colors.map((color) => ({ color })),
});
export const fill = (...paints: Json[]): Json => ({
  kind: "fillLayers",
  layers: paints.map((paint) => ({ paint })),
});

// A 20x10 red SVG drawing, for images the painter must draw as vectors.
export const redSvg = Buffer.from(
  '<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="#ff0000"/></svg>',
);
export const redSvgHash = createHash("sha256").update(redSvg).digest("hex");
export const RED_SVG = `asset-${redSvgHash}.svg`;
files.set(RED_SVG, redSvg);
export const redSvgPaint = {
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
      ["of-two-units", shadows([{ sum: [em(0.1), px(2)] }, { sum: [em(0.25), px(-2)] }, px(0)])],
      ["wide-blur", shadows([px(0), px(0), px(16), "#ff0000"])],
      ["alpha", shadows([px(4), px(4), px(0), "#ff000080"])],
      ["em", shadows([em(0.15), em(0.1), em(0.05), "#ff0000"])],
      // The first layer is behind the second one.
      ["layers", shadows([px(6), px(6), px(0), "#ff0000"], [px(3), px(3), px(0), "#00cc00"])],
    ],
    text,
  );
  const red = shadows([px(3), px(3), px(0), "#ff0000"]);
  picture("textShadow", "none", [div({ textShadow: red }, text({ textShadow: shadows() }))]);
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
