type Data = Record<string, any>;
// Transitions of content that appears or goes away: where each one starts or ends.
// The result is a list of effects `{ phase, tracks?, geometry?, timing }`; one of a node that the
// platform adds has that node as `part`.

import { throughContainer, toContainerEdge, flipEffects } from "./motion-geometry.mts";
import { glassEffects } from "./motion-glass.mts";
import { glyphEffects } from "./motion-glyphs.mts";
import { pointOf, veilEffect } from "./motion-solvers.mts";
import { roundsEffect, zoomEffects } from "./motion-outlines.mts";
import { partTrack } from "./motion-tracks.mts";
import { partway } from "./motion-visual.mts";
import {
  argumentsOf,
  gap,
  isNode,
  isRecord,
  motionTable,
  numberOf,
  own,
  prepare,
  ruleOf,
} from "./motion-table.mts";

const CENTER = [0.5, 0.5];
const sideOf = (value: any) =>
  String(isRecord(value) ? value.edge : value)
    .replace(/^.*\./, "")
    .replace(/^from/, "")
    .toLowerCase();

const both = (phase: any, value: any) =>
  phase === "enter" ? [{ offset: 0, value }, { offset: 1 }] : [{ offset: 0 }, { offset: 1, value }];

// Keep timing and easing references while replacing only the pivoted amounts.
function pivoted(frames: any[], pivot: any, origin: any, rotate: any) {
  const moved = prepare("pivot", {
    frames: frames.map(({ value }: Data) => ({ value })),
    pivot,
    origin,
    rotate,
  });
  return moved?.map((value: any, i: number) => {
    const { value: _value, ...rest } = frames[i];
    if (rotate) return { ...rest, value, composition: "add" };
    return value === null ? rest : { ...rest, value };
  });
}

export function scaleTracks(
  platform: string,
  frames: any[],
  pivot: any = CENTER,
  origin: any = CENTER,
) {
  const tracks = [partTrack(platform, { part: "scale" }, frames)];
  const moved = pivoted(frames, pivot, origin, false);
  if (moved) tracks.push(partTrack(platform, { part: "translate" }, moved));
  return tracks;
}

export function rotateTracks(
  platform: string,
  frames: any[],
  pivot: any = CENTER,
  origin: any = CENTER,
) {
  const keyframes = pivoted(frames, pivot, origin, true);
  return [
    keyframes
      ? { property: "transform", part: "functions", keyframes }
      : partTrack(platform, { part: "rotate" }, frames),
  ];
}

const share = (value: any) => {
  if (isRecord(value) && Number.isFinite(value.fraction)) return value.fraction;
  return value === 0 ? 0 : gap("pixelSize");
};

/** The box that grows from or shrinks to a share of the node's size. */
function sizeEffect(rule: Data, values: Data, phase: any, end: any, context: any) {
  const extent =
    isRecord(end) && "width" in end
      ? [share(end.width), share(end.height)]
      : [share(end), share(end)];
  const size = {
    width: rule.size === "height" ? 1 : extent[0],
    height: rule.size === "width" ? 1 : extent[1],
  };
  const [x, y] = pointOf(values[rule.anchor] ?? rule.anchor, context.rtl);
  const clip = rule.clip === true || values[rule.clip] === true;
  return {
    geometry: {
      changes: "size",
      [phase === "enter" ? "from" : "to"]: size,
      anchor: { x, y },
      ...(clip ? { clip } : {}),
    },
  };
}

function endOf(rule: Data, values: Data, phase: any) {
  // `offset(x:y:)` gives the axes that `offset(_:)` gives together.
  const axes = rule.axes?.map((name: string) => values[name]);
  if (axes?.some((value: any) => value !== undefined)) return axes.map((value: any) => value ?? 0);
  const field = rule.end ?? rule[phase];
  const value = typeof field === "string" && field in values ? values[field] : field;
  if (typeof value === "string" && value === rule.end) gap("A motion value is not known", value);
  return value;
}

/** What one phase of a transition does to the node. */
function effectOf(rule: Data, values: Data, phase: any, context: any) {
  const { platform, rtl } = context;
  if (rule.veil) return veilEffect(rule, values, phase);
  if (rule.pages) {
    const { axis, way, space } = rule.pages;
    return prepare("scene", {
      platform,
      rule,
      phase,
      axis: String(values[axis]),
      way: String(values[way]),
      space: values[space] === Infinity ? "infinite" : values[space],
    });
  }
  if (rule.dims !== undefined || rule.covers || rule.opens || rule.still === phase)
    return prepare("scene", { rule, phase, platform, scheme: context.colorScheme });
  if (rule.rounds) return roundsEffect(rule, values, phase, context);
  const moves = rule.through
    ? throughContainer(rule.through, values, phase, context)
    : rule.toEdge && toContainerEdge(rule.toEdge, values, context);
  if (moves) return { tracks: [partTrack(platform, rule, both(phase, moves))] };
  const end = endOf(rule, values, phase);
  if (rule.holds !== undefined) return prepare("scene", { rule, phase });
  if (rule.size) return sizeEffect(rule, values, phase, end, context);
  if (rule.property)
    return {
      tracks: [
        {
          property: rule.property,
          keyframes: both(phase, { kind: "number", value: numberOf(platform, end, "end") }),
        },
      ],
    };
  if (rule.blur) return prepare("scene", { rule, phase, unit: motionTable(platform).unit });
  if (rule.part === "scale")
    return {
      tracks: scaleTracks(
        platform,
        both(phase, end),
        pointOf(values[rule.pivot] ?? CENTER, rtl),
        context.origin,
      ),
    };
  if (rule.mirrors && rtl)
    return effectOf(
      { ...rule, mirrors: false, end: undefined, [phase]: [-end[0], end[1]] },
      values,
      phase,
      context,
    );
  const isSide = isRecord(end) ? "edge" in end : typeof end === "string";
  if (!isSide) return { tracks: [partTrack(platform, rule, both(phase, end), context.unit)] };
  return prepare("scene", {
    platform,
    rule,
    phase,
    side: sideOf(end),
    axis: context.yAxis,
    rtl: !!rtl,
    transform: rule,
  });
}

/** The transitions that one argument of a call names, each with one of the timings of the call.
 * A name the rule does not have is one of the rule `else`. */
function namedTransitions(rule: Data, values: Data) {
  const name = values[rule.of];
  const entry = prepare("namedTransition", { table: rule.named, name: String(name).toLowerCase() });
  if (!entry && rule.else) return [{ type: rule.else, arguments: values }];
  if (!entry) gap("The transition is not known", String(name));
  if (entry.open) gap(entry.open, String(name));
  return [entry].flat();
}

/** The transitions that the options of a call name, with the length and curve of the call or those
 * of the platform. Only a rule with `several` takes more than the first. Without such an option the
 * new content is there at once. */
function optional(platform: string, rule: Data, values: Data, inner: any) {
  const options = [values[rule.optional]]
    .flat()
    .map((option: any) => String(option).replace(/^.*\./, ""));
  const named = options
    .map((option: any) => rule.prefix + option)
    .filter((name: string) => ruleOf(platform, "transitions", name));
  const timing = rule.timing ?? {
    type: rule.spec,
    arguments: {
      withDuration: values[rule.duration],
      options: options.map((option: any) => rule.prefix + option),
    },
  };
  return named
    .slice(0, rule.several ? undefined : 1)
    .flatMap((name: string) => inner(name, { timing }));
}

const PHASES: Record<string, string[]> = {
  enter: ["enter"],
  exit: ["exit"],
  both: ["enter", "exit"],
};

/** Every effect of a transition, with the timing its call or `context.timing` names. */
export function transitionEffects(platform: string, value: any, context: any): Data[] {
  const name = isNode(value) ? value.type : value;
  if (typeof name !== "string") gap("The transition is not known");
  const rule = ruleOf(platform, "transitions", name.replace(/^\./, ""));
  if (!rule) gap("The transition is not known", name);
  if (typeof rule.open === "string") gap(rule.open, name);
  const values = argumentsOf(rule, value.arguments);
  const inner = (transition: any, changes?: Data) =>
    transitionEffects(platform, transition, { ...context, ...changes });
  if (rule.all)
    return (Array.isArray(rule.all) ? rule.all : values[rule.all]).flatMap((transition: any) =>
      inner(transition),
    );
  if (rule.named)
    return namedTransitions(rule, values).flatMap(({ timing, ...chosen }: Data) =>
      inner(chosen, timing ? { timing: values[timing] } : {}),
    );
  if (rule.timed) return inner(values[rule.of], { timing: values[rule.timed] });
  if (rule.optional) return optional(platform, rule, values, inner);
  if (!rule.phase)
    return ["enter", "exit"].flatMap((phase: any) =>
      inner(values[rule[phase]]).filter((effect: any) => effect.phase === phase),
    );
  const timing = (rule.timing && values[rule.timing]) ?? context.timing;
  if (rule.flip)
    return PHASES[rule.phase].flatMap((phase: any) =>
      flipEffects(rule, phase, context.size).map((effect: any) => ({ phase, timing, ...effect })),
    );
  if (rule.zooms)
    return PHASES[rule.phase].flatMap((phase: any) => zoomEffects(rule, values, phase, context));
  if (rule.glyphs) return glyphEffects(rule, values, { ...context, platform });
  if (rule.glass)
    return PHASES[rule.phase].flatMap((phase: any) =>
      glassEffects(rule.glass, phase, context).map((effect: any) => ({ phase, timing, ...effect })),
    );
  const effects = PHASES[rule.phase].map((phase: any) => ({
    phase,
    timing,
    ...effectOf(rule, values, phase, { ...context, platform }),
  }));
  const [start, end] = (rule.progress ?? []).map((name: string) => values[name]);
  return start || (end ?? 1) !== 1
    ? effects.map((effect: any) => partway(effect, start, end))
    : effects;
}
