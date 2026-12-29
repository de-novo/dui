type Data = Record<string, any>;
// A text whose glyphs change one by one (SwiftUI's `contentTransition` with `numericText` and
// `interpolate`), as measured with scripts/platforms/motion-host-shared/Glyphs.swift. The glyphs are
// no nodes of the application, so each one is a part inside the new text, which is hidden until all
// of them are at rest. The old text goes at once.
import { restingAfter } from "./motion-solvers.mts";
import { clock } from "./rust.mts";
import { gap, prepare, isRecord } from "./motion-table.mts";
import { timingOf } from "./motion-timing.mts";
import { transform } from "./motion-tracks.mts";

const SIDES = ["x", "y", "width", "height"];
/** A glyph that keeps its character but not its size, in points, has another font. */
const SAME = 0.5;
const REST = { x: 0, y: 0 };
const ADDED = [{ property: "blendMode", value: { kind: "keyword", value: "plus-lighter" } }];

const number = (value: any) => ({ kind: "number", value });
const keyword = (value: any) => ({ kind: "keyword", value });
const px = (value: any) => ({ value, unit: "px" });
const length = (value: any) => ({ kind: "length", ...px(value) });
const constant = (property: any, value: any) => ({
  property,
  keyframes: [0, 1].map((offset: any) => ({ offset, value: keyword(value) })),
});
const way = (from: any, to: any) => [
  { offset: 0, value: from },
  { offset: 1, value: to },
];
const moved = ({ x, y }: Data) => transform({ translate: { x: px(x), y: px(y) } });
const scaled = (scale: any) => transform({ scale: { x: scale, y: scale } });
const blurred = (radius: any) => ({
  kind: "filters",
  operations: [{ kind: "blur", radius: px(radius) }],
});
const faded = (isNew: any) => ({
  property: "opacity",
  keyframes: isNew ? way(number(0), number(1)) : way(number(1), number(0)),
});

const isBox = (box: any) => isRecord(box) && SIDES.every((side: any) => Number.isFinite(box[side]));
const known = (glyph: any) =>
  isBox(glyph) && isBox(glyph.ink) && typeof glyph.text === "string"
    ? glyph
    : gap("The box or the ink of a glyph is not known", glyph?.text);

// Supply interned text handles so matching never serializes the glyph objects.
function changes(before: any, after: any) {
  const ids = new Map();
  const id = ({ text }: Data) => {
    if (!ids.has(text)) ids.set(text, ids.size);
    return ids.get(text);
  };
  const [start, end] = prepare("glyphRanges", { before: before.map(id), after: after.map(id) });
  const rests = [before, after].map((glyphs: any) => glyphs.slice(start));
  const [old, fresh] = rests.map((glyphs: any) => glyphs.slice(0, glyphs.length - end));
  const pairs = (from: any, count: number) =>
    Array.from({ length: count }, (_: any, index: number) => ({
      glyph: after.at(from + index),
      was: before.at(from + index),
    }));
  return { old, head: pairs(0, start), fresh, tail: pairs(-end, end) };
}

/** The node that stands for one glyph. It is seen only while the text changes. */
function partOf(id: any, glyph: any, style: any = []) {
  const { x, y, width, height, ink, text } = glyph;
  const middle = {
    transformOriginX: clock.glyph_origin(ink.x, ink.width, x),
    transformOriginY: clock.glyph_origin(ink.y, ink.height, y),
  };
  const sides = Object.entries({ left: x, top: y, width, height, ...middle }).map(
    ([property, value]: any) => ({ property, value: length(value) }),
  );
  return {
    id: `glyph-${id}`,
    place: "inside",
    text,
    style: [
      { property: "position", value: keyword("absolute") },
      ...sides,
      { property: "visibility", value: keyword("hidden") },
      ...style,
    ],
  };
}

const delayed = (spec: any, seconds: number) =>
  seconds ? { type: "delay", arguments: { animation: spec, delay: seconds } } : spec;

/** How long an animation of the text takes, in seconds. */
function lengthOf(platform: string, spec: any) {
  const { delayMs = 0, durationMs, iterations = 1, easing } = timingOf(platform, spec).timing;
  if (iterations === "infinite")
    gap("A text that changes again and again has no end at which it is seen itself");
  return clock.glyph_time(
    delayMs,
    durationMs === undefined ? restingAfter(easing, 1, 0) * 1000 : durationMs,
    durationMs === undefined ? 1 : iterations,
  );
}

/** Whether new glyphs come from above: the source says that it counts down, or gives the number. */
function isDown(rule: Data, values: Data, previousValue: any) {
  const value = values[rule.number];
  if (value === undefined) return values[rule.down] === true;
  if (![value, previousValue].every(Number.isFinite))
    gap("The number before or after the change is not known");
  return value < previousValue;
}

/** The effects of a glyph that comes or goes on springs of the system, whatever animation the
 * application gives. The next one begins a little later, and the last one no later than `most`. */
function rolling({ fade, move, scale, away, blur, apart, most }: Data, side: any) {
  return (part: any, { ink }: Data, isNew: any, index: number, count: number) => {
    const delay = clock.glyph_delay(index, count, apart, most);
    const course = (gone: any, there: any) => (isNew ? way(gone, there) : way(there, gone));
    const far = { x: 0, y: (isNew ? side : -side) * away * ink.height };
    return [
      {
        part,
        timing: delayed(fade, delay),
        tracks: [
          faded(isNew),
          { property: "transform", part: "scale", keyframes: course(scaled(scale), scaled(1)) },
          { property: "filter", keyframes: course(blurred(blur * ink.height), blurred(0)) },
        ],
      },
      {
        part,
        timing: delayed(move, delay),
        tracks: [
          { property: "transform", part: "translate", keyframes: course(moved(far), moved(REST)) },
        ],
      },
    ];
  };
}

/** A glyph that is there before and after the change goes to its new place as the application says. */
function keeping(part: any, { glyph, was }: Data, spec: any) {
  if (["width", "height"].some((side: any) => Math.abs(glyph.ink[side] - was.ink[side]) > SAME))
    gap("A glyph changes its font while the text changes", glyph.text);
  const from = { x: was.x - glyph.x, y: was.y - glyph.y };
  if (!from.x && !from.y) return [{ part }];
  return [
    {
      part,
      timing: spec,
      tracks: [
        { property: "transform", part: "translate", keyframes: way(moved(from), moved(REST)) },
      ],
    },
  ];
}

/** The effects of a new text. `glyphs` has those of the text `before` and `after` the change, each
 * with its `text`, the box of a text that has only this glyph, and the box of its `ink`, all in the
 * new text; and the `previousValue` where the source gives the number that is shown. */
export function glyphEffects(
  { glyphs: rule }: Data,
  values: Data,
  { platform, glyphs, timing: spec }: Data,
) {
  if (spec === undefined)
    gap("The transition has no animation of its own; the change that shows the content gives it");
  if (![glyphs?.before, glyphs?.after].every(Array.isArray))
    gap("The glyphs of the text are not known");
  const [before, after] = [glyphs.before, glyphs.after].map((all: any[]) => all.map(known));
  // Texts that add up fade over each other as a whole: what they have in common does not move.
  const { old, head, fresh, tail } = rule.adds
    ? { old: before, head: [], fresh: after, tail: [] }
    : changes(before, after);
  const change = rule.adds
    ? (part: any, _: any, isNew: any) => [{ part, timing: spec, tracks: [faded(isNew)] }]
    : rolling(rule, isDown(rule, values, glyphs.previousValue) ? -1 : 1);
  const changing = (all: any[], isNew: any) =>
    all.flatMap((glyph: any, index: number) =>
      change(
        partOf(`${isNew ? "new" : "old"}-${index + 1}`, glyph, rule.adds ? ADDED : []),
        glyph,
        isNew,
        index,
        all.length,
      ),
    );
  const staying = (all: any[], name: string) =>
    all.flatMap((one: any, index: number) =>
      keeping(partOf(`${name}-${index + 1}`, one.glyph), one, spec),
    );
  // A glyph lies over those before it in the new text, and they lie over the old ones.
  const effects = [
    ...changing(old, false),
    ...staying(head, "first"),
    ...changing(fresh, true),
    ...staying(tail, "last"),
  ];
  const seconds = Math.max(
    ...effects.map(({ timing }: Data) => (timing ? lengthOf(platform, timing) : 0)),
    0,
  );
  if (!seconds) return [];
  const all = { type: "linear", arguments: { duration: seconds } };
  const shown = [...new Map(effects.map(({ part }: Data) => [part.id, part])).values()].map(
    (part: any) => ({ part, timing: all, tracks: [constant("visibility", "visible")] }),
  );
  // What adds up does so among the glyphs, and not with what is behind the text.
  const text = {
    timing: all,
    tracks: [
      constant("visibility", "hidden"),
      ...(rule.adds ? [constant("isolation", "isolate")] : []),
    ],
  };
  return [text, ...shown, ...effects.filter(({ tracks }: Data) => tracks)].map((effect: any) => ({
    phase: "enter",
    ...effect,
  }));
}
