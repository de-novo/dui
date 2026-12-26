// The models of the cases that show one native value each (scripts/platforms/value-cases). A
// case holds only what an application sets on the toolkit's own objects, and the model holds
// what the converter makes of the same facts: nothing here says how dui should draw a case.
import { declare, location, px, textNode } from "./picture-content.mjs";
import { controlTree } from "../../native-map/controls.mjs";
import { withOwnConstraints } from "../../native-map/auto-layout-tree.mjs";
import { convertElement } from "../../../scripts/platforms/convert.mjs";
import { cases } from "../../../scripts/platforms/value-cases/index.mjs";
import { pictures } from "../../../scripts/platforms/value-cases/pictures.mjs";

const from = { syntax: "inline", text: "host", location };
const keyword = (value) => ({ kind: "keyword", value });
const environment = { contentSize: "large" };
const PLATFORM = { uikit: "iOS", iphone: "iOS", appkit: "macOS" };
/// The y axis of AppKit runs up unless a view says otherwise; those of the host do.
const DOWN = { macOS: { yAxis: "down" } };
const TOOLKIT = { iOS: "UIKit", macOS: "AppKit" };
const LOOK = { iOS: "uikit", macOS: "appkit" };

/// The style that the converter makes of the facts of one node. A fact it cannot convert is an
/// error: such a case would compare a picture without the value it is there for.
function styleOf({ facts, view }, platform, id) {
  const { style = [], unresolvedStyle = [], ...rest } = convertElement(facts.map(({ unit, ...fact }) => ({ ...fact, ...(unit ? { unit } : {}), owner: view, direction: "ltr", environment: { ...environment, ...fact.environment }, ...DOWN[platform], from })));
  if (unresolvedStyle.length) throw new Error(`${id}: ${unresolvedStyle.map((one) => one.reason).join("; ")}`);
  return { style, ...rest };
}

function pictureOf(name, id) {
  const literal = (value) => ({ kind: "literal", value });
  const style = [declare("display", keyword("block")), ...["width", "height"].map((side) => declare(side, { kind: "length", value: 100, unit: "percent" }))];
  return { kind: "element", id, tag: "img", location, style, props: { src: literal(`data:image/png;base64,${pictures[name].toString("base64")}`) } };
}

/// A picture of SF Symbols, which only the operating system has.
function symbolOf({ name, value }, { style, ...node }) {
  if (value !== undefined) style.push(declare("symbolVariableValue", { kind: "number", value }));
  return { kind: "element", tag: "Image", location, ...node, style, symbol: { set: "sf-symbols", name } };
}

/// The places of the texts of a node, from the frames that its facts give. A view of SwiftUI
/// has no frame of its own: its text is somewhere in the box around it.
function textPlaces(one, around = { x: 0, y: 0 }) {
  const own = one.facts.find(([input]) => input.endsWith(".frame"))?.[1];
  const frame = own ? { x: around.x + own.x.value, y: around.y + own.y.value, width: own.width.value, height: own.height.value } : around;
  const texts = one.text === undefined ? [] : [{ text: one.text, frame }];
  return texts.concat((one.children ?? []).flatMap((child) => textPlaces(child, frame)));
}

/// A control in the look of the platform, with a label.
function controlOf({ control, text }, look, { id, style, ...rest }) {
  const label = `${id}.label`;
  return { kind: "element", id, tag: "Control", location, style, ...rest, control: { ...control, look, slots: { label: [label] } }, children: [textNode(text, label)] };
}

/// A view and the popover that it opens: the view that opens a popover is its anchor.
function popoverOf(source, popover, platform, id) {
  const [name, box] = ["--source", nodeOf(popover, platform, id)];
  source.style.push(declare("anchorName", keyword(name)));
  box.style.push(declare("position", keyword("absolute")), declare("placementAnchor", keyword(name)));
  return [source, box];
}

function nodeOf(one, platform, id) {
  const { style, ...rest } = styleOf(one, platform, id);
  if (one.control) return controlOf(one, LOOK[platform], { id, style, ...rest });
  const children = (one.children ?? []).map((child, at) => nodeOf(child, platform, child.id ?? `${id}.${at}`));
  if (one.popover) children.splice(0, 1, ...popoverOf(children[0], one.popover[0], platform, `${id}.popover`));
  // The text systems of Apple keep every space and end a line where the text does, unless a
  // line break mode says that it does not wrap.
  if (one.text !== undefined) {
    style.unshift(declare("whiteSpace", keyword("pre-wrap")));
    children.unshift(textNode(one.text, `${id}.text`));
  }
  // A text of SwiftUI takes as little room as it is given, no more than its lines need, and
  // fills its last line.
  if (one.view === "Text") style.unshift(declare("minWidth", px(0)), declare("textWidthBasis", keyword("longest-line")), declare("textWidthRounding", keyword("device-pixel")), declare("truncationPosition", keyword("end-filled")));
  // A view that draws its own text draws nothing outside its bounds.
  if (one.text !== undefined && one.view !== "Text") style.unshift(...["overflowX", "overflowY"].map((name) => declare(name, keyword("clip"))));
  // A label asks for whole device pixels and centers its lines from top to bottom.
  if (one.view === "UILabel") style.unshift(declare("textWidthRounding", keyword("device-pixel")), declare("alignContent", keyword("center")));
  if (one.symbol) return symbolOf(one.symbol, { id, style, ...rest });
  // The view of a hosting controller centers what it holds.
  if (one.view === "SwiftUI") for (const property of ["alignItems", "justifyContent"]) style.push(declare(property, keyword("center")));
  if (one.view === "SwiftUI") style.push(declare("display", keyword("flex")));
  // An image view asks for the size of its picture, which the header of the file holds.
  if (one.view === "UIImageView") {
    const image = pictureOf(one.picture, id);
    const pixels = (at) => ({ kind: "literal", value: pictures[one.picture].readUInt32BE(at) });
    return { ...image, props: { ...image.props, intrinsicWidth: pixels(16), intrinsicHeight: pixels(20) }, style: [image.style[0], ...style], ...rest };
  }
  // The picture of a layer is the layer's own content: its values hold for the picture.
  if (one.picture) return { ...pictureOf(one.picture, id), style: [declare("display", keyword("block")), ...style], ...rest };
  return { kind: "element", id, tag: "div", location, style, ...rest, ...(children.length ? { children } : {}) };
}

/// A case as the reader of a whole tree hands it on: a view whose parent got its size later
/// knows the earlier one, and constraints stand on the views that they move.
function readTree(root, platform) {
  const named = ({ facts, children, popover, designed, ...rest }, container) => {
    const [width, height] = (designed ?? []).map((value) => ({ value, unit: "dp" }));
    return {
      ...rest,
      facts: facts.map(([path, value, unit, more]) => ({ platform, path, value, unit, container, ...more })),
      children: children?.map((child) => named(child, designed && { width, height })),
      ...(popover ? { popover: popover.map((one) => named(one)) } : {}),
    };
  };
  return withOwnConstraints(named(root));
}

/// A case that goes through the reader of whole trees as the views of an application do.
export function readerTree(root, platform) {
  const node = ({ view, facts, children, id, values }) => ({
    type: `${TOOLKIT[platform]}.${view}`,
    id,
    ...(values ? { arguments: values } : {}),
    facts: facts.map(([path, value, unit, more]) => ({ platform, path, value, ...(unit ? { unit } : {}), owner: view, direction: "ltr", environment, ...DOWN[platform], from, ...more })),
    ...(children ? { children: children.map(node) } : {}),
  });
  return controlTree({ ...node(root), id: "case.0", platform: platform.toLowerCase(), location }, convertElement);
}

/// The element of a case, which has to be converted whole.
function rootOf({ root, tree }, platform) {
  if (!tree) return nodeOf(readTree(root, platform), platform, "case.0");
  const element = readerTree(root, platform);
  const open = [element, ...(element.children ?? [])].flatMap(({ unresolvedStyle = [] }) => unresolvedStyle);
  if (open.length) throw new Error(open.map(({ reason }) => reason).join("; "));
  return element;
}

/// The measured document of a value host as the comparison reads one: each case with its frame.
export function valueCases(host, measured) {
  const found = Object.entries(measured.cases).map(([id, { size: [width, height], gap }]) => {
    // Some hosts read the tree from the running toolkit, including its row frames.
    const sample = measured.cases[id].root ? measured.cases[id] : undefined;
    const { exact, limit, root, shows } = sample ?? cases[host][id];
    const labels = textPlaces(root).map((place) => ({ ...place, text: shows ?? place.text }));
    return [id, { sample, kind: id, states: [], source: "case", scenes: {}, exact, limit, gap, geometry: { frame: { width, height } }, parts: { labels } }];
  });
  return { ...measured, colors: { window: measured.window }, cases: Object.fromEntries(found) };
}

/// What the look of a platform says of every text (`base`): an iPhone leaves the ascent of a font as it
/// is and puts the baseline on the next device pixel.
const BASE = { iphone: [declare("fontMetricsRounding", keyword("none")), declare("glyphPlacement", keyword("row-under"))] };

/// The model of one case: the window's color with the case at the margin.
export function valueModel(host, margin, background) {
  return (id, one, scene, width, height) => {
    const dark = scene.startsWith("dark");
    const { width: across, height: down } = one.geometry.frame;
    const place = { kind: "element", id: "case", tag: "div", location, style: [declare("position", keyword("absolute")), declare("left", px(margin)), declare("top", px(margin)), declare("width", px(across)), declare("height", px(down))], children: [rootOf(one.sample ?? cases[host][id], PLATFORM[host])] };
    const window = { kind: "element", id: "root", tag: "div", location, style: [...(BASE[host] ?? []), declare("position", keyword("relative")), declare("width", px(width)), declare("height", px(height)), declare("background", { kind: "color", value: background(one, dark) })], children: [place] };
    return {
      schemaVersion: 1,
      extractor: { name: "value-models", version: "1" },
      files: [{ path: "host", language: "swift", sha256: "0".repeat(64) }],
      components: [{ id: `host#${id}`, name: id, location, root: window }],
      documentStyle: { rootFontSize: { value: 17, unit: "px" }, colorScheme: dark ? "dark" : "light" },
    };
  };
}
