// Pieces of glass that come and go in one container (SwiftUI's `glassEffectTransition`), as
// measured with scripts/platforms/motion-host-shared/Glass.swift. A new piece starts from one that
// was there before: from the one it covers by half, else out of the nearest within the spacing of
// the container, else from its own place. One that goes takes the same way back to what is there
// after it.
import { gap, isRecord, numberOf } from "./motion-table.mts";
import { thinned } from "./motion-outlines.mts";
import { transform } from "./motion-tracks.mts";

const SIDES = ["x", "y", "width", "height"];
const AXES = [["x", "width"], ["y", "height"]];
/** Straight lines between the corners' keyframes miss them by no more, in points. */
const SEEN = 0.1;
const LOOKS = 128;
const ONE = { x: 1, y: 1 };
const DOWN = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map((corner) => `border${corner}RadiusY`);

const number = (value) => ({ kind: "number", value });
const keyword = (value) => ({ kind: "keyword", value });
const px = (value) => ({ value, unit: "px" });
const length = (value) => ({ kind: "length", ...px(value) });
const mix = (from, to, share) => from + (to - from) * share;

const known = (box) => (isRecord(box) && SIDES.every((side) => Number.isFinite(box[side])) ? box : gap("The box of a piece of glass is not known", box?.node));
const area = ({ width, height }) => width * height;
/** How far two boxes lie over each other along one axis, and as a negative number how far apart. */
const over = (one, other, [at, size]) => Math.min(one[at] + one[size], other[at] + other[size]) - Math.max(one[at], other[at]);
const distance = (one, other) => Math.hypot(...AXES.map((axis) => Math.max(-over(one, other, axis), 0)));

function covers(one, other) {
  const [across, down] = AXES.map((axis) => Math.max(over(one, other, axis), 0));
  return across * down >= Math.min(area(one), area(other)) / 2;
}

const nearest = (box, others) => others.toSorted((one, other) => distance(box, one) - distance(box, other))[0];

/** The part of a neighbour that a piece comes out of: no larger than either, at the side of the
 * neighbour where the piece goes. */
function partOf(neighbour, box) {
  return Object.fromEntries(
    AXES.flatMap(([at, size]) => {
      const extent = Math.min(neighbour[size], box[size]);
      return [[size, extent], [at, box[at] > neighbour[at] ? neighbour[at] + neighbour[size] - extent : neighbour[at]]];
    }),
  );
}

const has = (pieces, { node }) => pieces.some((piece) => piece.node === node);

/** The old piece that each new one starts from: in the order of the views the first that it covers
 * by half, or that covers it, and that no other has taken. */
function pairs(before, after) {
  const left = before.filter((piece) => !has(after, piece));
  const found = new Map();
  for (const piece of after.filter((one) => !has(before, one))) {
    const at = left.findIndex((other) => covers(piece, other));
    if (at >= 0) found.set(piece.node, left.splice(at, 1)[0]);
  }
  return found;
}

/** Where a piece is while it is not there, and how large it is drawn. */
function awayOf(rule, box, others, spacing) {
  // A piece that is many times as large does not come out of a small one.
  const fits = rule.near ? others.filter((other) => distance(box, other) <= spacing && area(box) < rule.times * area(other)) : [];
  const near = nearest(box, fits);
  if (near) return { box: partOf(near, box), scale: { x: rule.near, y: rule.near }, isNear: true };
  const larger = (size) => Math.min(rule.scale, 1 + rule.most / box[size]);
  return { box, scale: { x: larger("width"), y: larger("height") } };
}

/** The keyframes of a value that is `away` and then as laid out. */
function framed(phase, away, there) {
  const [from, to] = phase === "enter" ? [away, there] : [there, away];
  return [{ offset: 0, value: from }, { offset: 1, value: to }];
}

/** The keyframes of values that do not go straight from one end to the other: `values` gives them
 * for the share of the way to the piece as laid out, and `written` makes the value of a frame. */
function bent(phase, values, written) {
  const rows = Array.from({ length: LOOKS + 1 }, (_, index) => {
    const share = index / LOOKS;
    return [share, ...values(phase === "enter" ? share : 1 - share)];
  });
  return thinned(rows, SEEN).map(([offset, ...row]) => ({ offset, value: written(row) }));
}

const moved = ([x, y]) => transform({ translate: { x: { value: x, unit: "px" }, y: { value: y, unit: "px" } } });
const scaled = (scale) => transform({ scale });
const moves = (keyframes) => ({ property: "transform", part: "translate", keyframes });
const scales = (phase, scale) => ({ property: "transform", part: "scale", keyframes: framed(phase, scaled(scale), scaled(ONE)) });
const constant = (property, value) => ({ property, keyframes: framed("enter", keyword(value), keyword(value)) });

/** The glass has another size than the piece, whose content keeps its layout. */
function resized(phase, box, away) {
  const area = ({ width, height }) => ({ kind: "clipShape", clips: [{ shape: { xywh: { x: px(0), y: px(0), width: px(width), height: px(height) } } }] });
  if (AXES.every(([, size]) => away.box[size] === box[size])) return [];
  return [{ property: "decorationArea", keyframes: framed(phase, area(away.box), area(box)) }];
}

/** The corners keep their radius, or half of the shorter side as drawn, while the piece is scaled. */
function corners(phase, box, away, radius) {
  const radii = (there) => {
    const at = AXES.map(([axis]) => mix(away.scale[axis], 1, there));
    const drawn = Math.min(radius, ...AXES.map(([, size], axis) => (mix(away.box[size], box[size], there) * at[axis]) / 2));
    return at.map((scale) => drawn / scale);
  };
  const track = (property, axis) => ({ property, keyframes: bent(phase, (there) => [radii(there)[axis]], ([value]) => length(value)) });
  return [track("borderRadius", 0), ...(away.scale.x === away.scale.y ? [] : DOWN.map((property) => track(property, 1)))];
}

/** A piece that comes from its own place or out of a neighbour. Its middle goes straight, and it is
 * scaled around the middle of the box that it is laid out in. */
function scaledPiece(phase, box, away, radius) {
  const shift = (there) =>
    AXES.map(([at, size]) => {
      const [scale, extent] = [mix(away.scale[at], 1, there), mix(away.box[size], box[size], there)];
      const middle = mix(away.box[at] + away.box[size] / 2, box[at] + box[size] / 2, there);
      return middle - (scale * extent) / 2 - box[at] - (box[size] * (1 - scale)) / 2;
    });
  const place = shift(0).some((value) => Math.abs(value) > 1e-9) ? [moves(bent(phase, shift, moved))] : [];
  return [...place, scales(phase, away.scale), ...resized(phase, box, away), ...corners(phase, box, away, radius)];
}

const faded = (phase) => ({ property: "opacity", keyframes: framed(phase, number(0), number(1)) });

/** What is on the glass fades and gets sharp. */
function blurred(phase, radius, fades) {
  const blur = (value) => ({ kind: "filters", operations: [{ kind: "blur", radius: { value, unit: "px" } }] });
  return [...(fades ? [faded(phase)] : []), { property: "filter", keyframes: framed(phase, blur(radius), blur(0)) }];
}

/** One piece becomes another: the glass is that of the new one, which starts from the box of the old
 * one. What lies on each keeps to the top left of the glass and is scaled around the middle of
 * its piece while one fades in and the other out. */
function becoming(rule, phase, box, other, content) {
  const place = moves(framed(phase, moved(AXES.map(([at]) => other[at] - box[at])), moved([0, 0])));
  const glass = phase === "enter" ? resized(phase, box, { box: other }) : [constant("visibility", "hidden")];
  const scale = rule.near;
  const lying = content.map((given) => {
    const { node, ...own } = known(given);
    const toward = AXES.map(([at, size]) => (box[at] + box[size] / 2 - own[at] - own[size] / 2) * (1 - scale));
    const shown = phase === "exit" ? [constant("visibility", "visible")] : [];
    return { node, tracks: [...shown, faded(phase), moves(framed(phase, moved(toward), moved([0, 0]))), scales(phase, { x: scale, y: scale })] };
  });
  return [{ tracks: [place, ...glass] }, ...lying];
}

/** Pieces with the same identifiers (`glassEffectID`) in the same order are the same pieces, wherever
 * they are: none comes and none goes. */
const areSame = (before, after) => before.length === after.length && before.every(({ id }, index) => id !== undefined && id === after[index].id);

/** The effects of one phase. `glass` has the `node` of the piece, the boxes of all pieces of the
 * container `before` and `after` the change in the order of the views, each with its `node` and
 * where the source gives one its `id`, the `spacing` of the container, and `content`: the nodes that
 * lie on the piece, each with its box. Without a `cornerRadius` the piece is a
 * capsule, the shape of `glassEffect`. */
export function glassEffects(rule, phase, { platform, glass, cornerRadius = Infinity }) {
  const { before, after, content } = glass ?? gap("The pieces of glass in the container are not known");
  if (![before, after].every(Array.isArray)) gap("The pieces of glass in the container are not known");
  if (!has([...before, ...after], glass)) gap("The box of a piece of glass is not known", glass.node);
  if (!Array.isArray(content)) gap("The nodes on the glass are not known");
  const [own, others] = (phase === "enter" ? [after, before] : [before, after]).map((pieces) => pieces.map(known));
  const box = own.find(({ node }) => node === glass.node);
  if (!box || has(others, glass) || areSame(before, after)) return [];
  const taken = rule.near ? pairs(before, after) : new Map();
  const other = phase === "enter" ? taken.get(box.node) : after.find(({ node }) => taken.get(node)?.node === box.node);
  if (other) return becoming(rule, phase, box, other, content);
  const away = awayOf(rule, box, others, rule.near ? numberOf(platform, glass.spacing ?? rule.spacing, "spacing") : 0);
  const tracks = [...scaledPiece(phase, box, away, cornerRadius), ...(away.isNear ? [] : [faded(phase)])];
  return [{ tracks }, ...content.map(({ node }) => ({ node, tracks: blurred(phase, rule.blur, away.isNear) }))];
}
