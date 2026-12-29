// Cases of a platform host that set style values in the toolkit's own way, instead of drawing
// one control of a look. Their models come from the converters of the native inputs, so a
// picture that is equal proves the value and its conversion.

import fs from "node:fs";
import path from "node:path";
import { appResources } from "../../../scripts/platforms/android-app.mjs";
import { androidLayout } from "../../../scripts/platforms/android.mjs";
import { controlTree } from "../../../adapters/native-map/content-host.mts";
import { convertElement } from "../../native-map/offline-styles.mts";
import { repoRoot } from "./chrome-models.mjs";
import { location, textNode } from "./picture-content.mjs";
import { readPng } from "./png.mjs";

const ANDROID_APP = path.join(repoRoot, "scripts/platforms/android-host/app/res");
const NAMES = "http://schemas.android.com/apk/res/android ";
let resources;

/// The control of an element in the scheme and the states of the case, with its texts.
function controlOf({ control, controlTexts = {} }, id, { scheme, states }) {
  const slots = Object.entries(controlTexts).map(([slot, text]) => [slot, textNode(text, `${id}/${slot}`)]);
  const state = [...new Set([...(control.state ?? []), ...states])];
  const named = Object.fromEntries(slots.map(([slot, { id: text }]) => [slot, [text]]));
  return {
    control: { ...control, scheme, ...(state.length ? { state } : {}), ...(slots.length ? { slots: named } : {}) },
    children: slots.map(([, node]) => node),
  };
}

/// A picture of the hosts, as the properties of an image.
function image(name) {
  const file = path.join(ANDROID_APP, "drawable-nodpi", name);
  const bytes = fs.readFileSync(file);
  const { width, height } = readPng(file);
  const literal = (value) => ({ kind: "literal", value });
  return { tag: "img", props: { intrinsicWidth: literal(width), intrinsicHeight: literal(height), src: { kind: "literal", value: `data:image/png;base64,${bytes.toString("base64")}` } } };
}

/// The picture that a view of the application shows, as an image with its bytes.
function pictureOf({ tag, attributes }) {
  const name = attributes?.[`${NAMES}src`]?.match(/^@drawable\/(\w+)$/)?.[1];
  if (tag !== "ImageView" || !name) return { tag };
  return image(`${name}.png`);
}

/// The tree of the elements that a converter gave as a list with the place of each parent.
export function treeOf(elements, scene) {
  const nodes = elements.map((one, at) => {
    // An edge constraint names its neighbour by the id that the layout gives it.
    const id = one.attributes?.[`${NAMES}id`]?.replace(/^@\+?id\//, "") ?? `layout.${at}`;
    const drawn = one.control ? controlOf(one, id, scene) : { children: [] };
    const { style } = one;
    // The picture itself is no style: it is read above.
    const unresolvedStyle = one.unresolvedStyle.filter(({ text }) => !text.startsWith("android:src="));
    return { kind: "element", id, ...pictureOf(one), location, style, ...(unresolvedStyle.length ? { unresolvedStyle } : {}), ...drawn };
  });
  elements.forEach(({ parent }, at) => {
    if (parent !== null) nodes[parent].children.push(nodes[at]);
  });
  return nodes[0];
}

// Android Host.java records system.scales and names each picture with
// Screen.scale(). Studio.java sets the hardware density from that same
// Screen (MEDIUM or XHIGH). The comparison scale only selects a capture.
export function androidPictureDensity(system, pictureScale) {
  if (!Array.isArray(system?.scales)) return undefined;
  return system.scales.find((density) => (density === 1 || density === 2) && density === pictureScale);
}

/// The model of a layout of the Android host's application, whose file the case names.
export function androidTree(one, scheme, system, pictureScale) {
  resources ??= appResources(ANDROID_APP);
  const file = path.join(ANDROID_APP, "layout", one.source);
  const density = androidPictureDensity(system, pictureScale);
  const elements = androidLayout(location.file, fs.readFileSync(file), { direction: "ltr", resources, density });
  return treeOf(elements, { scheme, states: one.states });
}

/// Bars that stay on the screen take room of their own; others only show while something scrolls.
export const androidEnvironment = (one) =>
  /fadeScrollbars="false"/.test(fs.readFileSync(path.join(ANDROID_APP, "layout", one.source), "utf8")) ? { language: "en-US", languageSource: "state", scrollbar: { type: "classic" } } : undefined;

// --- Cases that a host records as elements with the facts of its toolkit ---

const word = (value) => ({ kind: "keyword", value });
const length = (value) => ({ kind: "length", value, unit: "dp" });
const declared = (style, text) =>
  Object.entries(style).map(([property, value]) => ({ property, value, from: { syntax: "inline", text, location } }));

/// A text field without decoration, whose text stands at its very edge.
const BARE_FIELD = {
  appearance: word("none"),
  ...Object.fromEntries(["borderWidth", "paddingTop", "paddingBottom", "paddingStart", "paddingEnd"].map((side) => [side, length(0)])),
  background: { kind: "color", value: "#00000000" },
};

/// The name of the widget that a popover belongs to.
const ANCHOR = "--anchor";

/// What a widget of each toolkit is before its arguments say anything, by its name.
const WIDGETS = {
  Flutter: {
    "": { boxSizing: word("border-box"), shrink: { kind: "number", value: 0 }, pixelSnapping: word("none") },
    // The cursor is as high as its line, unless `cursorHeight` says otherwise.
    input: { ...BARE_FIELD, caretHeight: { kind: "length", value: 1, unit: "lh" } },
    Paragraph: { display: word("block"), whiteSpace: word("pre-wrap") },
    Span: { display: word("inline") },
    RawScrollbar: { overflowX: word("hidden"), overflowY: word("scroll") },
    ListWheelScrollView: { overflowY: word("auto"), scrollSnapType: word("y mandatory") },
    Stack: { position: word("relative") },
  },
  Compose: {
    "": { boxSizing: word("border-box"), shrink: { kind: "number", value: 0 }, pixelSnapping: word("round") },
    // A basic text field: no decoration, and the text at its very edge.
    input: BARE_FIELD,
    // Text that is not to move stands on whole pixels, glyph by glyph (`TextMotion.Static`).
    Text: { display: word("block"), whiteSpace: word("pre-wrap"), glyphPlacement: word("pixel"), glyphAdvanceRounding: word("device-pixel") },
    Paragraph: { display: word("block") },
    Span: { display: word("inline") },
  },
  GTK: {
    "": { boxSizing: word("border-box"), shrink: { kind: "number", value: 0 }, pixelSnapping: word("text-point"), textWidthRounding: word("whole"), fontMetricsRounding: word("none") },
    input: { ...BARE_FIELD, caretHeight: { kind: "length", value: 1, unit: "lh" } },
    Box: { display: word("flex"), direction: word("row") },
    // A label that is wider than its text has it in the middle (`xalign`).
    Label: { textAlign: word("center") },
    // A line is as high as the text in it, whatever the font of the view.
    TextView: { display: word("block"), whiteSpace: word("pre-wrap"), lineStrutFontSize: length(0), lineStrutLineHeight: { kind: "number", value: 0 }, lineStrutLeading: { kind: "number", value: 0 } },
    TextTag: { display: word("inline") },
    // It asks for no room for what it scrolls, only for the size it was given.
    ScrolledWindow: { overflowX: word("scroll"), overflowY: word("scroll"), width: length(0), height: length(0) },
    Room: { position: word("relative") },
    Popover: { position: word("absolute"), placementAnchor: word(ANCHOR) },
  },
};

/// The parts of an element that are no style of the toolkit: its text, its picture, where its
/// parent puts it, the family of a font of its own, and the row a wheel starts at.
function partsOf({ selection, value, states, picture, at, anchors, scrollbar, family }) {
  const style = {
    ...(family ? { fontFamily: word(family) } : {}),
    ...(anchors ? { anchorName: word(ANCHOR) } : {}),
    ...(at ? { position: word("absolute"), left: length(at.left), top: length(at.top) } : {}),
    ...(scrollbar ? { scrollbarThickness: length(scrollbar.thickness), scrollbarColor: { kind: "scrollbarColor", thumb: scrollbar.color, track: "#00000000" } } : {}),
  };
  if (selection) return { marks: [{ property: "background", value: { kind: "color", value: selection.color }, when: { highlight: "selection" }, from: { syntax: "inline", text: "selection", location } }], style };
  if (picture) return { ...image(picture), style };
  if (value === undefined) return { style };
  const literal = (text) => ({ kind: "literal", value: text });
  const focused = states?.includes("focused") ? { "data-dui-control-focused": literal("") } : {};
  return { props: { type: literal("text"), value: literal(value), ...focused }, style };
}

/// `parent` is the direction of the row or column that the piece stands in, where a rule asks.
function factNode(piece, platform, id, parent) {
  const { tag, facts = [], children = [], text } = piece;
  const from = { syntax: "inline", text: tag, location };
  const given = facts.map((fact) => ({ platform, direction: "ltr", ...(parent ? { parent } : {}), ...fact, from: { ...from, text: fact.path } }));
  const { style, unresolvedStyle } = convertElement(given, undefined, { unordered: true });
  const { style: placed, marks = [], ...parts } = partsOf(piece);
  const along = piece.orientation === "vertical" ? { direction: word("column") } : {};
  const base = { ...WIDGETS[platform]?.[""], ...WIDGETS[platform]?.[tag], ...along, ...placed };
  const inside = text === undefined ? [] : [textNode(text, `${id}/text`)];
  children.forEach((child, at) => {
    const node = factNode(child, platform, `${id}.${at}`, piece.orientation);
    // The row that a wheel starts at stands in its middle.
    if (piece.item !== undefined) node.style.push(...declared({ scrollSnapAlign: word("center center"), ...(at === piece.item ? { initialScrollTarget: word("nearest") } : {}) }, tag));
    inside.push(node);
  });
  return { kind: "element", id, tag, location, ...parts, style: [...declared(base, tag), ...style, ...marks], ...(unresolvedStyle.length ? { unresolvedStyle } : {}), children: inside };
}

const pieces = (piece) => [piece, ...(piece.children ?? []).flatMap(pieces)];
/// The selected part of a case, from the places of its first and last letters in the whole text.
export function factSelection({ tree }) {
  if (!tree.selection) return undefined;
  const texts = [];
  const walk = (piece, id) => {
    if (piece.text !== undefined) texts.push([`${id}/text`, piece.text]);
    piece.children?.forEach((child, at) => walk(child, `${id}.${at}`));
  };
  walk(tree, "case");
  const point = (at, last) => {
    let before = 0;
    for (const [node, text] of texts) {
      const offset = at - before;
      if (offset < text.length || (last && offset === text.length)) return { node, offset: Buffer.byteLength(text.slice(0, offset)) };
      before += text.length;
    }
    throw new Error("the selection goes past the text");
  };
  return { start: point(tree.selection.start, false), end: point(tree.selection.end, true) };
}

/// A case with a scroll bar draws it all the time.
export const factEnvironment = ({ tree }) =>
  pieces(tree).some(({ scrollbar }) => scrollbar) ? { language: "en-US", languageSource: "state", scrollbar: { type: "classic" } } : undefined;

/// A control that an app gave a style, whose `type` and arguments the converter reads.
function widgetTree(platform, tree) {
  const whole = (fact) => ({ platform, direction: "ltr", ...fact, from: { syntax: "inline", text: fact.path, location } });
  // A widget in an argument of another has its facts as well.
  const read = (value) => {
    if (Array.isArray(value)) return value.map(read);
    if (!value || typeof value !== "object") return value;
    return Object.fromEntries(Object.entries(value).map(([name, one]) => [name, name === "facts" ? one.map(whole) : read(one)]));
  };
  return controlTree({ platform: platform.toLowerCase(), type: tree.type, arguments: read(tree.arguments), facts: tree.facts.map(whole), location, id: "case" }, convertElement);
}

/// Every control of the tree in the scheme the host drew it in.
function inScheme(node, scheme) {
  if (node.control) node.control.scheme ??= scheme;
  for (const child of node.children ?? []) inScheme(child, scheme);
  return node;
}

/// The model of a case whose `tree` holds the widgets and what they were given.
export const factTree = (platform) => (one, scheme) =>
  one.tree.type ? inScheme(widgetTree(platform, one.tree), scheme) : factNode(one.tree, platform, "case");
