type Data = Record<string, any>;
// Transitions that the application builds from the framework's own transition widgets, such as
// a `transitionBuilder` that returns `FadeTransition(opacity: animation, child: child)`. The
// fact gives the returned widgets as calls: `"animation"` is the animation that the builder
// receives, `"child"` its child, and a `Tween` or `CurvedAnimation` names its `parent`.
import { curveOf, flipped } from "./motion-solvers.mts";
import { argumentsOf, prepare, gap, isNode, own, ruleOf } from "./motion-table.mts";
import { changeTiming, curved } from "./motion-timing.mts";
import { transitionEffects } from "./motion-transitions.mts";

/** The builder's animation as `{ begin, end, curve, reverseCurve }`: the values it runs
 * through and the curve it puts on the animation it receives. */
function runOf(platform: string, value: any): Data {
  if (value === "animation") return { begin: 0, end: 1 };
  const rule = isNode(value) ? ruleOf(platform, "drives", value.type) : undefined;
  if (!rule) gap("builder", isNode(value) ? value.type : undefined);
  const values = argumentsOf(rule, value.arguments);
  const parent = runOf(platform, values[rule.of]);
  if (rule.curve) {
    if (parent.curve) gap("builder", value.type);
    return {
      ...parent,
      curve: values[rule.curve],
      reverseCurve: values[rule.reverse] ?? values[rule.curve],
    };
  }
  const [begin, end] = [values[rule.begin], values[rule.end]];
  if (begin === undefined || end === undefined) gap("A motion value is not known", value.type);
  if (parent.begin !== 0 || parent.end !== 1) gap("builder", value.type);
  return { ...parent, begin, end };
}

/** The framework transitions of a built tree from the outside in, each with its run. */
function layersOf(platform: string, built: any): Data[] {
  if (built === undefined || built === "child") return [];
  const known = isNode(built) ? ruleOf(platform, "builders", built.type) : undefined;
  if (!known) gap("builder", isNode(built) ? built.type : undefined);
  const { child, ...given } = built.arguments ?? {};
  const values = argumentsOf(known, given);
  const rule = known.by ? own(known.ways, String(values[known.by]).replace(/^.*\./, "")) : known;
  return [
    { rule: { ...known, ...rule }, values, run: runOf(platform, values[known.value]) },
    ...layersOf(platform, child),
  ];
}

/** One layer in one phase: the transition of the table that does the same, and the curve. */
function effectsOf(
  platform: string,
  { rule, values, run }: Data,
  phase: any,
  forwards: any,
  context: any,
) {
  // On the way out the animation runs back, unless the builder has one of its own for it.
  const [far, rest] = forwards ? [run.end, run.begin] : [run.begin, run.end];
  const kind = prepare("builderEnd", {
    rule,
    integer: Number.isInteger(rest),
    equal: rule.rest !== "whole" && String(rule.rest) === String(rest),
  });
  const end = kind === "turns" ? far - rest : kind === "share" ? { fraction: far } : far;
  const kept = Object.fromEntries((rule.with ?? []).map((name: string) => [name, values[name]]));
  const effects = transitionEffects(
    platform,
    { type: rule[phase], arguments: { [rule.as]: end, ...kept } },
    context,
  );
  const curve =
    run.curve === undefined
      ? undefined
      : curveOf(platform, phase === "exit" && !forwards ? run.reverseCurve : run.curve);
  return effects.map((effect: any) => ({
    ...effect,
    curve: curve && curved(phase === "exit" && !forwards ? flipped(curve) : curve),
  }));
}

const isLinear = ({ easing }: Data) => easing === undefined || easing.kind === "linear";

/** The curve of the builder runs over the one of the animation that it receives. */
function withCurve({ curve, tracks, ...effect }: Data, timing: any) {
  if (!curve) return { ...effect, ...(tracks ? { tracks } : {}), timing };
  if (isLinear(timing))
    return { ...effect, ...(tracks ? { tracks } : {}), timing: { ...timing, easing: curve } };
  if (!tracks) gap("builtCurve");
  const eased = tracks.map(({ keyframes: [first, ...rest], ...track }: Data) => ({
    ...track,
    keyframes: [{ ...first, easing: curve }, ...rest],
  }));
  return { ...effect, tracks: eased, timing };
}

/** The effects of the builders that `rule` names, or nothing where the application gives none.
 * Their timing is already the one of the model. */
export function builtEffects(
  platform: string,
  rule: Data,
  values: Data,
  { filled, ...context }: Data,
) {
  const written = Object.entries(rule.builds ?? {}).filter(
    ([, { builder }]: any) => values[builder] !== undefined,
  );
  if (!written.length) return undefined;
  return written.flatMap(([phase, { builder, timing: spec, forwards }]: any) => {
    const { timing } = changeTiming(
      platform,
      filled(values[spec], values) ?? gap("A motion value is not known", spec),
      phase === "exit",
    );
    return layersOf(platform, values[builder]).flatMap((layer: any) =>
      effectsOf(platform, layer, phase, forwards, context).map((effect: any) =>
        withCurve(effect, timing),
      ),
    );
  });
}
