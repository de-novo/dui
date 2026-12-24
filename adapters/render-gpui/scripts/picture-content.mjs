// What an application puts into a control, as nodes of the model. The hosts record it as a list
// of pieces that name their slot (`content`), or as the pieces of each slot (`slots`).

export const location = { file: "host", line: 1, column: 1, start: 0, end: 1 };
export const declare = (property, value) => ({ property, value, from: { syntax: "inline", text: "host", location } });
export const px = (value) => ({ kind: "length", value, unit: "px" });
const literal = (value) => ({ kind: "literal", value });
const keyword = (value) => ({ kind: "keyword", value });

/// A size as the model writes it: `extraLarge` is `extra-large`.
export const sizeName = (size) => size?.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

/// The size the app gives a control, as a container gives one, and how far below and beside the edges of the
/// picture it starts: the app's layout, not the look.
const GIVEN_SIDES = { width: "width", height: "height", top: "marginTop", start: "marginStart", elevation: "elevation", rowDividerInsetCapStart: "rowDividerInsetCapStart", rowDividerInsetCapEnd: "rowDividerInsetCapEnd" };
export const givenStyle = (given) => [
  ...Object.entries(GIVEN_SIDES).filter(([name]) => given[name] != null).map(([name, property]) => declare(property, px(given[name]))),
  ...(given.rowDividerColor ? [declare("rowDividerColor", { kind: "color", value: given.rowDividerColor })] : []),
];

/// The text of a control, as the application wrote it.
export const textNode = (text, id) => ({ kind: "text", id, location, parts: [literal(text)] });

/// A solid block in the content color that stands for a picture, as a vector: a background has
/// no such color. `size` is one side of a square, or the width and the height.
function blockOf(size, id) {
  const [width, height] = [size, size].flat();
  const path = { kind: "element", id: `${id}/shape`, tag: "path", location, style: [declare("fillPaint", keyword("currentcolor"))], props: { d: literal(`M0 0H${width}V${height}H0Z`) } };
  const style = [declare("display", keyword("block")), declare("width", px(width)), declare("height", px(height)), declare("shrink", { kind: "number", value: 0 })];
  const props = { viewBox: literal(`0 0 ${width} ${height}`), width: literal(`${width}`), height: literal(`${height}`) };
  return { kind: "element", id, tag: "svg", location, style, props, children: [path] };
}

/// A block in a color of its own. A side without a length fills the place it is in, as an image
/// does that the toolkit scales.
function boxOf({ width, height, color }, id) {
  const side = (length) => (length === undefined ? { kind: "length", value: 100, unit: "percent" } : px(length));
  return { kind: "element", id, tag: "div", location, style: [declare("width", side(width)), declare("height", side(height)), declare("background", { kind: "color", value: color })] };
}

/// A box that covers the room it gets, in a color.
function coverOf(color, id) {
  const fill = keyword("fill");
  return { kind: "element", id, tag: "div", location, style: [declare("width", fill), declare("height", fill), declare("background", { kind: "color", value: color })], children: [] };
}

/// A text that the host fades, such as the placeholder in a cell of a table, or draws in a color of
/// its own.
function styledOf({ text, opacity, color }, id) {
  const style = [...(opacity ? [declare("opacity", { kind: "number", value: opacity })] : []), ...(color ? [declare("color", { kind: "color", value: color })] : [])];
  return { kind: "element", id, tag: "span", location, style, children: [textNode(text, `${id}.text`)] };
}

/// A text in a font of its own, such as a name in a list of fonts.
function facedOf({ text, face: { family, weight, slant } }, id) {
  const style = [declare("fontFamily", keyword(`"${family}"`)), declare("fontWeight", { kind: "number", value: weight }), ...(slant ? [declare("fontStyle", keyword(slant))] : [])];
  return { kind: "element", id, tag: "span", location, style, children: [textNode(text, `${id}.text`)] };
}

/// A piece as a host may shorten it: a text alone.
const written = (piece) => (typeof piece === "string" ? { text: piece } : piece);

/// A place that the app made `width` wide, such as the cell of a column or a pane, and what it holds.
function placeOf(pieces, width, id, parent, onSurface) {
  const children = pieces.map((piece, at) => pieceOf(written(piece), `${id}.${at}`, parent, onSurface));
  return { kind: "element", id, tag: "div", location, style: [declare("width", px(width))], children };
}

/** The colors that the application gives a control. */
const ownColor = (given) => ["accentColor", "background"].filter((name) => given[name]).map((name) => declare(name, { kind: "color", value: given[name] }));

/// Another control with content of its own, in the look, scheme and window of its parent.
function controlOf({ kind, variant, size, states = [], state = states, numbers, width, given = width && { width }, label, ...owner }, id, parent, onSurface) {
  const control = { kind, look: parent.look, scheme: parent.scheme };
  Object.assign(control, variant && { variant }, size && { size: sizeName(size) }, numbers && { numbers });
  const all = [...state, ...(parent.state ?? []).filter((one) => one === "inactive")];
  if (all.length) control.state = all;
  const children = contentNodes(label === undefined ? owner : { slots: { label: [label] } }, id, control, onSurface);
  return { kind: "element", id, tag: "Control", location, control, ...(given ? { style: [...givenStyle(given), ...ownColor(given)] } : {}), ...(children.length ? { children } : {}) };
}

/// A piece that the app put at a place of its own, by its left and its top.
function putAt({ at: [left, top], ...piece }, id, parent, onSurface) {
  const style = [declare("position", keyword("absolute")), declare("left", px(left)), declare("top", px(top))];
  return { kind: "element", id, tag: "div", location, style, children: [pieceOf(piece, `${id}.0`, parent, onSurface)] };
}

/// One piece: a text, a piece `at` a place, a place with pieces of its own, a block (`block` or
/// `box`, in the content color, one of its own, or that of the app's icon theme when it is `themed`),
/// the space that takes what is left, a box over the whole room, or a control. `onSurface` is the content color of the window by its scheme.
function pieceOf(piece, id, parent, onSurface) {
  if (piece.at) return putAt(piece, id, parent, onSurface);
  if (piece.face) return facedOf(piece, id);
  if (piece.opacity || (piece.text !== undefined && piece.color)) return styledOf(piece, id);
  if (piece.holds) return placeOf(piece.holds, piece.width, id, parent, onSurface);
  if (piece.text !== undefined && piece.width) return placeOf([piece.text], piece.width, id, parent, onSurface);
  if (piece.text !== undefined) return textNode(piece.text, id);
  if (piece.space) return { kind: "element", id, tag: "Spacer", location, style: [declare("grow", { kind: "number", value: 1 })] };
  if (piece.cover) return coverOf(piece.cover === true ? onSurface[parent.scheme] : piece.cover, id);
  const block = piece.block ?? piece.box;
  if (block?.color && block.color !== "ink") return boxOf(block, id);
  if (piece.themed) return { ...blockOf(block, id), control: { kind: "theme-icon", look: parent.look, scheme: parent.scheme } };
  return block ? blockOf(block.color ? [block.width, block.height] : block, id) : controlOf(piece, id, parent, onSurface);
}

const piecesOf = ({ content = [], slots = {} }) => [
  ...content,
  ...Object.entries(slots).flatMap(([slot, items]) => items.map((item) => ({ slot, ...written(item) }))),
];

/// The content of `owner` as nodes, with the names of their slots in `control`.
export function contentNodes(owner, id, control, onSurface) {
  return piecesOf(owner).map(({ slot, ...piece }, at) => {
    const node = pieceOf(piece, `${id}.${at}`, control, onSurface);
    if (slot && slot !== "content") ((control.slots ??= {})[slot] ??= []).push(node.id);
    return node;
  });
}
