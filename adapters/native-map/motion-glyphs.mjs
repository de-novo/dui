// A text whose glyphs change one by one (SwiftUI's `contentTransition` with `numericText` and
// `interpolate`), as measured with scripts/platforms/motion-host-shared/Glyphs.swift. The glyphs are
// no nodes of the application, so each one is a part inside the new text, which is hidden until all
// of them are at rest. The old text goes at once.
import { restingAfter } from "./motion-springs.mjs";
import { gap, isRecord } from "./motion-table.mjs";
import { timingOf } from "./motion-timing.mjs";
import { transform } from "./motion-tracks.mjs";

const SIDES = ["x", "y", "width", "height"];
/** A glyph that keeps its character but not its size, in points, has another font. */
const SAME = 0.5;
const REST = { x: 0, y: 0 };
const ADDED = [{ property: "blendMode", value: { kind: "keyword", value: "plus-lighter" } }];

const number = (value) => ({ kind: "number", value });
const keyword = (value) => ({ kind: "keyword", value });
const px = (value) => ({ value, unit: "px" });
const length = (value) => ({ kind: "length", ...px(value) });
const constant = (property, value) => ({ property, keyframes: [0, 1].map((offset) => ({ offset, value: keyword(value) })) });
const way = (from, to) => [{ offset: 0, value: from }, { offset: 1, value: to }];
const moved = ({ x, y }) => transform({ translate: { x: px(x), y: px(y) } });
const scaled = (scale) => transform({ scale: { x: scale, y: scale } });
const blurred = (radius) => ({ kind: "filters", operations: [{ kind: "blur", radius: px(radius) }] });
const faded = (isNew) => ({ property: "opacity", keyframes: isNew ? way(number(0), number(1)) : way(number(1), number(0)) });

const isBox = (box) => isRecord(box) && SIDES.every((side) => Number.isFinite(box[side]));
const known = (glyph) => (isBox(glyph) && isBox(glyph.ink) && typeof glyph.text === "string" ? glyph : gap("The box or the ink of a glyph is not known", glyph?.text));

/** How many glyphs two texts have in common from their first one on. */
function alike(one, other) {
  const first = one.findIndex(({ text }, index) => text !== other[index]?.text);
  return first < 0 ? one.length : first;
}

/** What stays are the glyphs that both texts begin with (`head`) and then those that both end with
 * (`tail`). All glyphs between them are others, even the same ones in the same place. */
function changes(before, after) {
  const start = alike(before, after);
  const rests = [before, after].map((glyphs) => glyphs.slice(start));
  const end = alike(...rests.map((glyphs) => glyphs.toReversed()));
  const [old, fresh] = rests.map((glyphs) => glyphs.slice(0, glyphs.length - end));
  const pairs = (from, count) => Array.from({ length: count }, (_, index) => ({ glyph: after.at(from + index), was: before.at(from + index) }));
  return { old, head: pairs(0, start), fresh, tail: pairs(-end, end) };
}

/** The node that stands for one glyph. It is seen only while the text changes. */
function partOf(id, glyph, style = []) {
  const { x, y, width, height, ink, text } = glyph;
  const middle = { transformOriginX: ink.x + ink.width / 2 - x, transformOriginY: ink.y + ink.height / 2 - y };
  const sides = Object.entries({ left: x, top: y, width, height, ...middle }).map(([property, value]) => ({ property, value: length(value) }));
  return { id: `glyph-${id}`, place: "inside", text, style: [{ property: "position", value: keyword("absolute") }, ...sides, { property: "visibility", value: keyword("hidden") }, ...style] };
}

const delayed = (spec, seconds) => (seconds ? { type: "delay", arguments: { animation: spec, delay: seconds } } : spec);

/** How long an animation of the text takes, in seconds. */
function lengthOf(platform, spec) {
  const { delayMs = 0, durationMs, iterations = 1, easing } = timingOf(platform, spec).timing;
  if (iterations === "infinite") gap("A text that changes again and again has no end at which it is seen itself");
  return (durationMs === undefined ? delayMs + restingAfter(easing, 1, 0) * 1000 : delayMs + durationMs * iterations) / 1000;
}

/** Whether new glyphs come from above: the source says that it counts down, or gives the number. */
function isDown(rule, values, previousValue) {
  const value = values[rule.number];
  if (value === undefined) return values[rule.down] === true;
  if (![value, previousValue].every(Number.isFinite)) gap("The number before or after the change is not known");
  return value < previousValue;
}

/** The effects of a glyph that comes or goes on springs of the system, whatever animation the
 * application gives. The next one begins a little later, and the last one no later than `most`. */
function rolling({ fade, move, scale, away, blur, apart, most }, side) {
  return (part, { ink }, isNew, index, count) => {
    const delay = count > 1 ? index * Math.min(apart, most / (count - 1)) : 0;
    const course = (gone, there) => (isNew ? way(gone, there) : way(there, gone));
    const far = { x: 0, y: (isNew ? side : -side) * away * ink.height };
    return [
      { part, timing: delayed(fade, delay), tracks: [faded(isNew), { property: "transform", part: "scale", keyframes: course(scaled(scale), scaled(1)) }, { property: "filter", keyframes: course(blurred(blur * ink.height), blurred(0)) }] },
      { part, timing: delayed(move, delay), tracks: [{ property: "transform", part: "translate", keyframes: course(moved(far), moved(REST)) }] },
    ];
  };
}

/** A glyph that is there before and after the change goes to its new place as the application says. */
function keeping(part, { glyph, was }, spec) {
  if (["width", "height"].some((side) => Math.abs(glyph.ink[side] - was.ink[side]) > SAME)) gap("A glyph changes its font while the text changes", glyph.text);
  const from = { x: was.x - glyph.x, y: was.y - glyph.y };
  if (!from.x && !from.y) return [{ part }];
  return [{ part, timing: spec, tracks: [{ property: "transform", part: "translate", keyframes: way(moved(from), moved(REST)) }] }];
}

/** The effects of a new text. `glyphs` has those of the text `before` and `after` the change, each
 * with its `text`, the box of a text that has only this glyph, and the box of its `ink`, all in the
 * new text; and the `previousValue` where the source gives the number that is shown. */
export function glyphEffects({ glyphs: rule }, values, { platform, glyphs, timing: spec }) {
  if (spec === undefined) gap("The transition has no animation of its own; the change that shows the content gives it");
  if (![glyphs?.before, glyphs?.after].every(Array.isArray)) gap("The glyphs of the text are not known");
  const [before, after] = [glyphs.before, glyphs.after].map((all) => all.map(known));
  // Texts that add up fade over each other as a whole: what they have in common does not move.
  const { old, head, fresh, tail } = rule.adds ? { old: before, head: [], fresh: after, tail: [] } : changes(before, after);
  const change = rule.adds ? (part, _, isNew) => [{ part, timing: spec, tracks: [faded(isNew)] }] : rolling(rule, isDown(rule, values, glyphs.previousValue) ? -1 : 1);
  const changing = (all, isNew) => all.flatMap((glyph, index) => change(partOf(`${isNew ? "new" : "old"}-${index + 1}`, glyph, rule.adds ? ADDED : []), glyph, isNew, index, all.length));
  const staying = (all, name) => all.flatMap((one, index) => keeping(partOf(`${name}-${index + 1}`, one.glyph), one, spec));
  // A glyph lies over those before it in the new text, and they lie over the old ones.
  const effects = [...changing(old, false), ...staying(head, "first"), ...changing(fresh, true), ...staying(tail, "last")];
  const seconds = Math.max(...effects.map(({ timing }) => (timing ? lengthOf(platform, timing) : 0)), 0);
  if (!seconds) return [];
  const all = { type: "linear", arguments: { duration: seconds } };
  const shown = [...new Map(effects.map(({ part }) => [part.id, part])).values()].map((part) => ({ part, timing: all, tracks: [constant("visibility", "visible")] }));
  // What adds up does so among the glyphs, and not with what is behind the text.
  const text = { timing: all, tracks: [constant("visibility", "hidden"), ...(rule.adds ? [constant("isolation", "isolate")] : [])] };
  return [text, ...shown, ...effects.filter(({ tracks }) => tracks)].map((effect) => ({ phase: "enter", ...effect }));
}
