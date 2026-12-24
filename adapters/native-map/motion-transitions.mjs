// Transitions of content that appears or goes away: where each one starts or ends.
// The result is a list of effects `{ phase, tracks?, geometry?, timing }`; one of a node that the
// platform adds has that node as `part`.
import { coverEffect } from "./motion-covers.mjs";
import { flipEffects } from "./motion-flips.mjs";
import { throughContainer, toContainerEdge } from "./motion-container.mjs";
import { glassEffects } from "./motion-glass.mjs";
import { glyphEffects } from "./motion-glyphs.mjs";
import { pointOf } from "./motion-places.mjs";
import { roundsEffect } from "./motion-rounds.mjs";
import { partTrack, transform } from "./motion-tracks.mjs";
import { partway } from "./motion-partway.mjs";
import { veilEffect } from "./motion-veils.mjs";
import { zoomEffects } from "./motion-zooms.mjs";
import { argumentsOf, gap, isNode, isRecord, motionTable, numberOf, own, ruleOf } from "./motion-table.mjs";

const CENTER = [0.5, 0.5];
const OPPOSITE = { leading: "trailing", trailing: "leading", left: "right", right: "left", top: "bottom", bottom: "top" };
const sideOf = (value) => String(isRecord(value) ? value.edge : value).replace(/^.*\./, "").replace(/^from/, "").toLowerCase();

/** The place just outside the node's own box at one side. */
function outside(side, rtl) {
  const start = rtl ? 1 : -1;
  const places = { leading: [start, 0], trailing: [-start, 0], left: [-1, 0], right: [1, 0], top: [0, -1], bottom: [0, 1] };
  const place = own(places, side) ?? gap("The side is not known", side);
  return place.map((fraction) => ({ fraction }));
}

const both = (phase, value) => (phase === "enter" ? [{ offset: 0, value }, { offset: 1 }] : [{ offset: 0 }, { offset: 1, value }]);

/** The change that keeps `pivot` in place while the node scales around its own origin. */
function pivotTrack(platform, frames, pivot, origin) {
  const shift = (scale, axis) => ({ fraction: (pivot[axis] - origin[axis]) * (1 - (Array.isArray(scale) ? scale[axis] : scale)) });
  const moved = frames.map(({ value, ...rest }) => (value === undefined ? rest : { ...rest, value: [shift(value, 0), shift(value, 1)] }));
  return partTrack(platform, { part: "translate" }, moved);
}

/** The tracks that scale around a point. */
export function scaleTracks(platform, frames, pivot = CENTER, origin = CENTER) {
  const tracks = [partTrack(platform, { part: "scale" }, frames)];
  if (pivot.some((share, axis) => share !== origin[axis])) tracks.push(pivotTrack(platform, frames, pivot, origin));
  return tracks;
}

/** A turn around a point, as a list that moves the point to the origin and back. */
export function rotateTracks(platform, frames, pivot = CENTER, origin = CENTER) {
  const [x, y] = pivot.map((share, axis) => (share - origin[axis]) * 100);
  if (!x && !y) return [partTrack(platform, { part: "rotate" }, frames)];
  const move = (sign) => ({ translate: { x: { value: sign * x, unit: "percent" }, y: { value: sign * y, unit: "percent" } } });
  const keyframes = frames.map(({ value = 0, ...rest }) => ({
    ...rest,
    value: transform(move(-1), { rotate: { degrees: value } }, move(1)),
    composition: "add",
  }));
  return [{ property: "transform", part: "functions", keyframes }];
}

const share = (value) => {
  if (isRecord(value) && Number.isFinite(value.fraction)) return value.fraction;
  return value === 0 ? 0 : gap("pixelSize");
};

/** The box that grows from or shrinks to a share of the node's size. */
function sizeEffect(rule, values, phase, end, context) {
  const extent = isRecord(end) && "width" in end ? [share(end.width), share(end.height)] : [share(end), share(end)];
  const size = { width: rule.size === "height" ? 1 : extent[0], height: rule.size === "width" ? 1 : extent[1] };
  const [x, y] = pointOf(values[rule.anchor] ?? rule.anchor, context.rtl);
  const clip = rule.clip === true || values[rule.clip] === true;
  return { geometry: { changes: "size", [phase === "enter" ? "from" : "to"]: size, anchor: { x, y }, ...(clip ? { clip } : {}) } };
}

function endOf(rule, values, phase) {
  // `offset(x:y:)` gives the axes that `offset(_:)` gives together.
  const axes = rule.axes?.map((name) => values[name]);
  if (axes?.some((value) => value !== undefined)) return axes.map((value) => value ?? 0);
  const field = rule.end ?? rule[phase];
  const value = typeof field === "string" && field in values ? values[field] : field;
  if (typeof value === "string" && value === rule.end) gap("A motion value is not known", value);
  return value;
}

/** The sides a rule exchanges. `flipped` is a rule whose top is where y ends: in a view of AppKit
 * that depends on its axis. */
function sidesOf({ sides, flipped }, named, { yAxis }) {
  if (!flipped || !/top|bottom/.test(named)) return sides;
  return own({ up: {}, down: sides }, yAxis) ?? gap("flippedSide");
}

/** What one phase of a transition does to the node. */
function effectOf(rule, values, phase, context) {
  const { platform, rtl } = context;
  if (rule.veil) return veilEffect(rule, values, phase);
  const cover = coverEffect(rule, values, phase, context);
  if (cover) return cover;
  if (rule.rounds) return roundsEffect(rule, values, phase, context);
  if (rule.still === phase) return { tracks: [{ property: "opacity", keyframes: fading(phase, rule.fades) }] };
  const moves = rule.through ? throughContainer(rule.through, values, phase, context) : rule.toEdge && toContainerEdge(rule.toEdge, values, context);
  if (moves) return { tracks: [partTrack(platform, rule, both(phase, moves))] };
  const end = endOf(rule, values, phase);
  if (rule.holds !== undefined) return { tracks: [constant("opacity", rule.holds)], ...(rule.fill ? { fill: rule.fill } : {}) };
  if (rule.size) return sizeEffect(rule, values, phase, end, context);
  if (rule.property) return { tracks: [{ property: rule.property, keyframes: both(phase, { kind: "number", value: numberOf(platform, end, "end") }) }] };
  if (rule.blur) return { tracks: [{ property: "filter", keyframes: blurring(phase, rule.blur, motionTable(platform).unit) }] };
  if (rule.part === "scale") return { tracks: scaleTracks(platform, both(phase, end), pointOf(values[rule.pivot] ?? CENTER, rtl), context.origin) };
  if (rule.mirrors && rtl) return effectOf({ ...rule, mirrors: false, end: undefined, [phase]: [-end[0], end[1]] }, values, phase, context);
  const isSide = isRecord(end) ? "edge" in end : typeof end === "string";
  if (!isSide) return { tracks: [partTrack(platform, rule, both(phase, end), context.unit)] };
  const named = sideOf(end);
  const side = own(sidesOf(rule, named, context), named) ?? named;
  const turned = (rule.oppositeExit && phase === "exit") || rule.opposite;
  const tracks = [partTrack(platform, rule, both(phase, outside(turned ? OPPOSITE[side] : side, rtl)))];
  if (rule.fades) tracks.push({ property: "opacity", keyframes: fading(phase, rule.fades) });
  // What moves over the other content lies above it, whatever their order.
  if (rule.raised) tracks.push(constant("zIndex", 1));
  return { tracks };
}

/** The content is there `share` of the way after it came, and as long before it goes. */
function fading(phase, share) {
  const shown = (offset, value) => ({ offset, value: { kind: "number", value } });
  if (share === true) return both(phase, { kind: "number", value: 0 });
  return phase === "enter" ? [shown(0, 0), shown(share, 1), shown(1, 1)] : [shown(0, 1), shown(1 - share, 1), shown(1, 0)];
}

/** The content is blurred by `radius` while it is away. */
function blurring(phase, radius, unit) {
  const blurred = (offset, value) => ({ offset, value: { kind: "filters", operations: [{ kind: "blur", radius: { value, unit } }] } });
  return phase === "enter" ? [blurred(0, radius), blurred(1, 0)] : [blurred(0, 0), blurred(1, radius)];
}

/** A track that keeps one value while the animation lasts. */
const constant = (property, value) => ({ property, keyframes: [0, 1].map((offset) => ({ offset, value: { kind: "number", value } })) });

/** The entry of a table whose name ends a name of the source: `slide-down` of
 * `GTK_REVEALER_TRANSITION_TYPE_SLIDE_DOWN`. */
function entryOf(table, value) {
  const name = String(value).toLowerCase().replaceAll("_", "-");
  const known = Object.keys(table).filter((entry) => `-${name.replaceAll(".", "-")}`.endsWith(`-${entry}`));
  return table[known.sort((one, other) => other.length - one.length)[0]];
}

/** The transitions that one argument of a call names, each with one of the timings of the call.
 * A name the rule does not have is one of the rule `else`. */
function namedTransitions(rule, values) {
  const name = values[rule.of];
  const entry = entryOf(rule.named, name);
  if (!entry && rule.else) return [{ type: rule.else, arguments: values }];
  if (!entry) gap("The transition is not known", String(name));
  if (entry.open) gap(entry.open, String(name));
  return [entry].flat();
}

/** The transitions that the options of a call name, with the length and curve of the call or those
 * of the platform. Only a rule with `several` takes more than the first. Without such an option the
 * new content is there at once. */
function optional(platform, rule, values, inner) {
  const options = [values[rule.optional]].flat().map((option) => String(option).replace(/^.*\./, ""));
  const named = options.map((option) => rule.prefix + option).filter((name) => ruleOf(platform, "transitions", name));
  const timing = rule.timing ?? { type: rule.spec, arguments: { withDuration: values[rule.duration], options: options.map((option) => rule.prefix + option) } };
  return named.slice(0, rule.several ? undefined : 1).flatMap((name) => inner(name, { timing }));
}

const PHASES = { enter: ["enter"], exit: ["exit"], both: ["enter", "exit"] };

/** Every effect of a transition, with the timing its call or `context.timing` names. */
export function transitionEffects(platform, value, context) {
  const name = isNode(value) ? value.type : value;
  if (typeof name !== "string") gap("The transition is not known");
  const rule = ruleOf(platform, "transitions", name.replace(/^\./, ""));
  if (!rule) gap("The transition is not known", name);
  if (typeof rule.open === "string") gap(rule.open, name);
  const values = argumentsOf(rule, value.arguments);
  const inner = (transition, changes) => transitionEffects(platform, transition, { ...context, ...changes });
  if (rule.all) return (Array.isArray(rule.all) ? rule.all : values[rule.all]).flatMap((transition) => inner(transition));
  if (rule.named) return namedTransitions(rule, values).flatMap(({ timing, ...chosen }) => inner(chosen, timing ? { timing: values[timing] } : {}));
  if (rule.timed) return inner(values[rule.of], { timing: values[rule.timed] });
  if (rule.optional) return optional(platform, rule, values, inner);
  if (!rule.phase) return ["enter", "exit"].flatMap((phase) => inner(values[rule[phase]]).filter((effect) => effect.phase === phase));
  const timing = (rule.timing && values[rule.timing]) ?? context.timing;
  if (rule.flip) return PHASES[rule.phase].flatMap((phase) => flipEffects(rule, phase, context.size).map((effect) => ({ phase, timing, ...effect })));
  if (rule.zooms) return PHASES[rule.phase].flatMap((phase) => zoomEffects(rule, values, phase, context));
  if (rule.glyphs) return glyphEffects(rule, values, { ...context, platform });
  if (rule.glass) return PHASES[rule.phase].flatMap((phase) => glassEffects(rule.glass, phase, context).map((effect) => ({ phase, timing, ...effect })));
  const effects = PHASES[rule.phase].map((phase) => ({ phase, timing, ...effectOf(rule, values, phase, { ...context, platform }) }));
  const [start, end] = (rule.progress ?? []).map((name) => values[name]);
  return start || (end ?? 1) !== 1 ? effects.map((effect) => partway(effect, start, end)) : effects;
}
