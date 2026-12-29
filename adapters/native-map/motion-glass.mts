type Data = Record<string, any>;
// Pieces of glass that come and go in one container (SwiftUI's `glassEffectTransition`), as
// measured with scripts/platforms/motion-host-shared/Glass.swift. A new piece starts from one that
// was there before: from the one it covers by half, else out of the nearest within the spacing of
// the container, else from its own place. One that goes takes the same way back to what is there
// after it.
import { gap, isRecord, numberOf, motion } from "./motion-table.mts";

import { transform } from "./motion-tracks.mts";

const SIDES = ["x", "y", "width", "height"];
const AXES = [
  ["x", "width"],
  ["y", "height"],
];
const ONE = { x: 1, y: 1 };
const DOWN = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map(
  (corner: any) => `border${corner}RadiusY`,
);

const number = (value: any) => ({ kind: "number", value });
const keyword = (value: any) => ({ kind: "keyword", value });
const px = (value: any) => ({ value, unit: "px" });
const length = (value: any) => ({ kind: "length", ...px(value) });
const known = (box: any) =>
  isRecord(box) && SIDES.every((side: any) => Number.isFinite(box[side]))
    ? box
    : gap("The box of a piece of glass is not known", box?.node);
const rect = ({ x, y, width, height }: Data) => ({ x, y, width, height });
const has = (pieces: any, { node }: Data) => pieces.some((piece: any) => piece.node === node);

/** The old piece that each new one starts from: in the order of the views the first that it covers
 * by half, or that covers it, and that no other has taken. */
function pairs(before: any, after: any) {
  const left = before.filter((piece: any) => !has(after, piece));
  const found = new Map();
  const fresh = after.filter((one: any) => !has(before, one));
  const indices = motion(
    { solve: "glassPairs" },
    { before: left.map(rect), after: fresh.map(rect) },
  );
  indices.forEach((index: number, i: number) => {
    if (index !== null) found.set(fresh[i].node, left[index]);
  });
  return found;
}

/** The keyframes of a value that is `away` and then as laid out. */
function framed(phase: any, away: any, there: any) {
  const [from, to] = phase === "enter" ? [away, there] : [there, away];
  return [
    { offset: 0, value: from },
    { offset: 1, value: to },
  ];
}

const moved = ([x, y]: any) =>
  transform({ translate: { x: { value: x, unit: "px" }, y: { value: y, unit: "px" } } });
const scaled = (scale: any) => transform({ scale });
const moves = (keyframes: any) => ({ property: "transform", part: "translate", keyframes });
const scales = (phase: any, scale: any) => ({
  property: "transform",
  part: "scale",
  keyframes: framed(phase, scaled(scale), scaled(ONE)),
});
const constant = (property: any, value: any) => ({
  property,
  keyframes: framed("enter", keyword(value), keyword(value)),
});

/** The glass has another size than the piece, whose content keeps its layout. */
function resized(phase: any, box: any, away: any) {
  const area = ({ width, height }: Data) => ({
    kind: "clipShape",
    clips: [{ shape: { xywh: { x: px(0), y: px(0), width: px(width), height: px(height) } } }],
  });
  if (AXES.every(([, size]: any) => away.box[size] === box[size])) return [];
  return [{ property: "decorationArea", keyframes: framed(phase, area(away.box), area(box)) }];
}

// The Rust sampler returns only the rows kept by the displacement bound.
function scaledPiece(phase: any, box: any, away: any) {
  const place = away.shift
    ? [moves(away.shift.map(([offset, x, y]: any) => ({ offset, value: moved([x, y]) })))]
    : [];
  const track = (property: any, rows: any) => ({
    property,
    keyframes: rows.map(([offset, value]: any) => ({ offset, value: length(value) })),
  });
  return [
    ...place,
    scales(phase, away.scale),
    ...resized(phase, box, away),
    track("borderRadius", away.radius),
    ...(away.vertical ? DOWN.map((property: any) => track(property, away.vertical)) : []),
  ];
}

const faded = (phase: any) => ({
  property: "opacity",
  keyframes: framed(phase, number(0), number(1)),
});

/** What is on the glass fades and gets sharp. */
function blurred(phase: any, radius: any, fades: any) {
  const blur = (value: any) => ({
    kind: "filters",
    operations: [{ kind: "blur", radius: { value, unit: "px" } }],
  });
  return [
    ...(fades ? [faded(phase)] : []),
    { property: "filter", keyframes: framed(phase, blur(radius), blur(0)) },
  ];
}

/** One piece becomes another: the glass is that of the new one, which starts from the box of the old
 * one. What lies on each keeps to the top left of the glass and is scaled around the middle of
 * its piece while one fades in and the other out. */
function becoming(rule: Data, phase: any, box: any, other: any, content: any) {
  const place = moves(
    framed(phase, moved(AXES.map(([at]: any) => other[at] - box[at])), moved([0, 0])),
  );
  const glass =
    phase === "enter" ? resized(phase, box, { box: other }) : [constant("visibility", "hidden")];
  const scale = rule.near;
  const lying = content.map((given: any) => {
    const { node, ...own } = known(given);
    const toward = AXES.map(
      ([at, size]: any) => (box[at] + box[size] / 2 - own[at] - own[size] / 2) * (1 - scale),
    );
    const shown = phase === "exit" ? [constant("visibility", "visible")] : [];
    return {
      node,
      tracks: [
        ...shown,
        faded(phase),
        moves(framed(phase, moved(toward), moved([0, 0]))),
        scales(phase, { x: scale, y: scale }),
      ],
    };
  });
  return [{ tracks: [place, ...glass] }, ...lying];
}

/** Pieces with the same identifiers (`glassEffectID`) in the same order are the same pieces, wherever
 * they are: none comes and none goes. */
const areSame = (before: any, after: any) =>
  before.length === after.length &&
  before.every(({ id }: Data, index: number) => id !== undefined && id === after[index].id);

/** The effects of one phase. `glass` has the `node` of the piece, the boxes of all pieces of the
 * container `before` and `after` the change in the order of the views, each with its `node` and
 * where the source gives one its `id`, the `spacing` of the container, and `content`: the nodes that
 * lie on the piece, each with its box. Without a `cornerRadius` the piece is a
 * capsule, the shape of `glassEffect`. */
export function glassEffects(
  rule: Data,
  phase: any,
  { platform, glass, cornerRadius = Infinity }: Data,
) {
  const { before, after, content } =
    glass ?? gap("The pieces of glass in the container are not known");
  if (![before, after].every(Array.isArray))
    gap("The pieces of glass in the container are not known");
  if (!has([...before, ...after], glass))
    gap("The box of a piece of glass is not known", glass.node);
  if (!Array.isArray(content)) gap("The nodes on the glass are not known");
  const [own, others] = (phase === "enter" ? [after, before] : [before, after]).map((pieces: any) =>
    pieces.map(known),
  );
  const box = own.find(({ node }: Data) => node === glass.node);
  if (!box || has(others, glass) || areSame(before, after)) return [];
  const taken = rule.near ? pairs(before, after) : new Map();
  const other =
    phase === "enter"
      ? taken.get(box.node)
      : after.find(({ node }: Data) => taken.get(node)?.node === box.node);
  if (other) return becoming(rule, phase, box, other, content);
  const spacing = rule.near ? numberOf(platform, glass.spacing ?? rule.spacing, "spacing") : 0;
  const away = motion(
    { solve: "glassSamples" },
    {
      rule,
      box: rect(box),
      others: rule.near ? others.map(rect) : [],
      spacing,
      phase,
      radius: cornerRadius,
    },
  );
  const tracks = [...scaledPiece(phase, box, away), ...(away.isNear ? [] : [faded(phase)])];
  return [
    { tracks },
    ...content.map(({ node }: Data) => ({ node, tracks: blurred(phase, rule.blur, away.isNear) })),
  ];
}
