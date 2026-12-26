// Reference fixtures only. The SDK and the declarative model share source
// arguments. Neither reads geometry, text metrics or pixels from the other.
import { context, model, field, type Doc } from "../android-lengths/model.mts";
import { type Node } from "../metric-lengths/proof.mts";
import { withoutCell } from "../platform-proofs.mjs";
import type { Case } from "./controls.mts";
const location = { file: "host", line: 1, column: 1, start: 0, end: 1 };
const from = { syntax: "inline", text: "host", location };
const length = (property: string, value: number, unit = "dp") => ({
  property,
  value: { kind: "length", value, unit },
  from,
});
const color = (property: string) => ({
  property,
  value: { kind: "color", value: "#204080ff" },
  from,
});
const word = (property: string, value: string) => ({
  property,
  value: { kind: "keyword", value },
  from,
});
function box(id: string, w: number, h: number): Node & { tag: string } {
  return {
    id,
    kind: "element",
    tag: "div",
    location,
    children: [],
    style: [length("width", w), length("height", h), word("boxSizing", "border-box")],
  };
}
function clip(node: Node, c: Case) {
  node.style.push(
    word("position", "relative"),
    word("overflowX", "clip"),
    word("overflowY", "clip"),
  );
  if (c.kind === "round")
    for (const side of ["TopLeft", "TopRight", "BottomLeft", "BottomRight"])
      node.style.push(length("border" + side + "Radius", 16));
  const add = (x: number, y: number, w: number, h: number) => {
    const child = box("chip" + node.children.length, w, h);
    child.style.push(
      word("position", "absolute"),
      length("left", x),
      length("top", y),
      color("background"),
    );
    node.children.push(child);
  };
  if (c.kind === "field") add(0, 0, c.width, c.height);
  else
    for (const i of [0, 6, 15])
      for (const x of [i, c.width - i - 3]) for (const y of [i, c.height - i - 3]) add(x, y, 3, 3);
}
function marker(node: Node, c: Case, z: number) {
  node.style.push(
    word("display", "list-item"),
    word("listStyleType", "disc"),
    word("listStylePosition", "outside"),
    length("paddingStart", 32),
    word("whiteSpace", "pre"),
    length("lineHeight", 32),
    color("color"),
  );
  // The stock BulletSpan has a four-device-pixel radius and a two-pixel
  // gap at both densities. Keep those defaults when an override is deleted.
  node.style.push(length("listMarkerSize", 8 / z, "px"));
  node.style.push(
    c.kind === "size" ? length("listMarkerGap", 6) : length("listMarkerGap", 2 / z, "px"),
  );
}
export function documentOf(c: Case, w: number, h: number, z: number) {
  const node = box("layout.0", c.width, c.height);
  const markerCase = c.kind === "size" || c.kind === "space";
  if (markerCase) marker(node, c, z);
  else if (c.kind === "gap" || c.kind === "dash") {
    node.style.push(
      word("borderStyle", "dashed"),
      length("borderWidth", 2),
      color("borderColor"),
      length(c.kind === "gap" ? "borderDashLength" : "borderDashGap", c.kind === "gap" ? 7 : 3),
      length(c.property, 0, "px"),
    );
  } else clip(node, c);
  if (c.amount >= 0) node.style.push(length(c.property, c.amount));
  const doc = context(model(new Map([[c.name, { node, xml: JSON.stringify(c) }]]), c.name, w, h));
  if (markerCase) {
    const item = field(doc.components[0].root);
    // A space establishes a real line for the bullet without visible glyphs.
    Object.assign(item, {
      children: [
        { kind: "text", id: "spacer", location, parts: [{ kind: "literal", value: " " }] },
      ],
    });
  }
  return doc;
}
export function remove(doc: Doc, property: string, form = "length:dp") {
  const copy = structuredClone(doc);
  copy.components[0].root = withoutCell(copy.components[0].root, "style." + property + "=" + form);
  return copy;
}
