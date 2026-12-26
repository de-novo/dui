// The parts every table of `src/cell-rows` is written with: the row type, a short way to
// write a scene, and the reference CSS helpers. The reference is written from the CSS
// specifications on its own; nothing here reads the adapter (`src/browser/`).
import type { Json } from "../cells.js";
import { scalarCss, type SceneDecl, type SceneNode, type View } from "../fixturelib.js";

export type Style = Record<string, Json | string | number>;
/** The CSS of a value on an element of a tag, given the element's other winning values. */
export type ReferenceCss = (
  value: Json,
  view: View,
  values: Record<string, Json>,
  tag: string,
) => string[];

/** How one model property is proved on the web. */
export type CellRow = {
  /** The value of the token cell and of the parent in the inherit cell. */
  value: Json;
  /** The value the target holds before the cell's own; the baseline paints it. */
  contrast: Json;
  /** A scene in which the value visibly matters. Its target carries `target: true`. */
  scene: () => SceneNode;
  /** When only a percentage needs a different basis and a measured contrast. */
  percentScene?: { scene: () => SceneNode; minDifferentPixels: number };
  /** The browser-native CSS that draws a value, written from the specification. */
  css: ReferenceCss;
  mapping: string;
  /** The amounts of the number cell and its contrast, where `2` and `3.25` do not fit. */
  numbers?: [test: number, contrast: number];
  /** The amount of the length cell of a unit, where the shared example does not fit. */
  lengthAmount?: (unit: string) => number | undefined;
  /** The amount of the contrast of a length cell, where the shared `+ 13` does not fit. */
  lengthContrast?: (amount: number) => number;
  /** Markup attributes the reference draws a winning value with, where CSS has none. */
  attributes?: (value: Json) => Record<string, string>;
  /** CSS of each child of the element whose winning value this is. */
  childCss?: (
    value: Json,
    parentValues: Record<string, Json>,
    values: Record<string, Json>,
  ) => string[];
  /** Markup the reference appends as the element's last child for a winning value. */
  appendHtml?: (value: Json, view: View, values: Record<string, Json>) => string;
  /**
   * The element's own text, already escaped, as the reference writes it when the element
   * declares the property: for constructions on the glyphs rather than on the box.
   */
  textHtml?: (text: string, values: Record<string, Json>, view: View) => string;
  /** The reference writes the row's CSS only on an element with text of its own. */
  ownTextOnly?: boolean;
  /** The contrast of a keyword cell, where neither `value` nor `contrast` differs from it. */
  keywordContrast?: Record<string, Json>;
  /** Render input of every cell of the property. */
  input?: Json;
  /** The cells capture in a browser with classic scrollbars. */
  classicScrollbars?: boolean;
  /**
   * The reference and the baseline are captured in turn at the target's place on the page,
   * for scenes whose drawing Chrome rasterizes by page position (boxes turned in 3D).
   */
  stagesInTurn?: boolean;
};

/**
 * Amounts of the root-relative font units the shared `LENGTH_EXAMPLES` do not list, the
 * same as their element-relative units there.
 */
export const ROOT_FONT_UNIT_EXAMPLES: Record<string, number> = { rex: 2, rcap: 2, rch: 2, ric: 2 };

/**
 * Lengths of about 4 to 9 CSS pixels in every unit, in both views, for a property whose
 * effect saturates early: a divider inset longer than its segment, an elevation past the
 * last level, a clip margin past the overflow. Their contrast is twice as long.
 */
export function smallLength(unit: string): number {
  if (unit === "percent") return 30;
  if (unit === "em" || unit === "rem" || unit === "lh" || unit === "rlh") return 0.3;
  if (unit === "pt" || unit === "sp") return 4.5;
  if (/^([sld]?v|cq)/.test(unit)) return 0.5;
  if (unit === "px" || unit === "dp") return 6;
  return 0.6;
}

/** The row fields that give a property `smallLength` cells. */
export const SMALL_LENGTHS = {
  lengthAmount: smallLength,
  lengthContrast: (amount: number) => amount * 2,
};

/** `12px`, `50%`, `#0080ff`, a number, or else a keyword; an object is a model value. */
export function value(input: Json | string | number): Json {
  if (typeof input === "number") return { kind: "number", value: input };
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

const decls = (style: Style): SceneDecl[] =>
  Object.entries(style).map(([property, input]) => ({ property, value: value(input) }));

/** One element. `content` is its text or its children. */
export function el(
  tag: string,
  style: Style = {},
  content?: string | SceneNode[],
  props?: Record<string, unknown>,
): SceneNode {
  return {
    id: "",
    tag,
    ...(props ? { props } : {}),
    style: decls(style),
    ...(typeof content === "string" ? { text: content } : { children: content ?? [] }),
  };
}

export const div = (style: Style = {}, content?: string | SceneNode[]) => el("div", style, content);
export const span = (style: Style = {}, content?: string | SceneNode[]) =>
  el("span", style, content);

/** The element whose style the cell sets. */
export function target(node: SceneNode): SceneNode {
  return { ...node, target: true };
}

const PSEUDO_NAMES: Record<string, string> = {
  before: "before",
  after: "after",
  firstLetter: "first-letter",
  firstLine: "first-line",
};

function number(node: SceneNode, id: string): void {
  node.id = id;
  node.children?.forEach((child, index) => number(child, `${id}.${index}`));
  for (const [side, box] of Object.entries(node.generatedBoxes ?? {}))
    number(box, `${id}::${PSEUDO_NAMES[side] ?? side}`);
}

/**
 * The scene root: a 160x100 white page with 20px text, as the shared scenes have it. The
 * children are copied, because the generator changes the scene it is given.
 */
export function stage(children: SceneNode[], style: Style = {}): SceneNode {
  const root = div(
    {
      width: "160px",
      height: "100px",
      background: "#ffffff",
      fontSize: "20px",
      color: "#111111",
      position: "relative",
      ...style,
    },
    JSON.parse(JSON.stringify(children)) as SceneNode[],
  );
  number(root, "root");
  return root;
}

/** The scene's text value of a keyword, number, length or color. */
export function cssValue(input: Json, view: View): string | undefined {
  if (input.kind === "keyword") return String(input.value);
  return scalarCss(input, view);
}

/** One CSS property; `words` respells model keywords that CSS writes in another way. */
export function plain(name: string, words: Record<string, string> = {}): ReferenceCss {
  return (input, view) => {
    const text =
      input.kind === "keyword"
        ? (words[String(input.value)] ?? input.value)
        : cssValue(input, view);
    return text === undefined ? [] : [`${name}: ${text}`];
  };
}

export type RowSpec = Omit<CellRow, "value" | "contrast" | "mapping" | "keywordContrast"> & {
  value: Json | string | number;
  contrast: Json | string | number;
  keywordContrast?: Record<string, Json | string | number>;
  mapping?: string;
};

/** A row whose CSS is one property of the same meaning. */
export function row(spec: RowSpec, cssName?: string): CellRow {
  return {
    ...spec,
    value: value(spec.value),
    contrast: value(spec.contrast),
    keywordContrast:
      spec.keywordContrast &&
      Object.fromEntries(
        Object.entries(spec.keywordContrast).map(([word, own]) => [word, value(own)]),
      ),
    mapping:
      spec.mapping ??
      `adapter writes the model value as the CSS ${cssName ?? "construction"} of the same meaning`,
  };
}

/** A row for one CSS property, `plain` with that name. */
export function simple(
  cssName: string,
  spec: Omit<RowSpec, "css"> & { words?: Record<string, string> },
): CellRow {
  const { words, ...rest } = spec;
  return row({ ...rest, css: plain(cssName, words) }, cssName);
}
