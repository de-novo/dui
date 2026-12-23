// The bar at the top of a scroller that is pulled down past its start and springs back (source
// model §9). It keeps its place on the screen, so it and its background grow by the pull.
import { argumentsOf, gap, isRecord } from "./motion-table.mjs";
import { movementOf, sampled } from "./motion-simulations.mjs";
import { transform } from "./motion-tracks.mjs";

const pixels = (value) => ({ kind: "length", value, unit: "px" });
const EDGES = ["top", "right", "bottom", "left"];
const cover = [{ property: "position", value: { kind: "keyword", value: "absolute" } }, ...EDGES.map((property) => ({ property, value: pixels(0) }))];

const widthOf = (sizes, whose) => sizes?.[whose]?.width ?? gap("The width that bounds the title is not known", whose);

/** What a pull of some pixels does, by the numbers of the public Flutter source. `rest` is a
 * change that no one sees. */
const EFFECTS = {
  grow: ({ extent = gap("The height of the bar at rest is not known") }) => ({ property: "height", rest: 0.05, at: (pull) => extent + pull, value: pixels }),
  blur: () => ({ property: "backdropBlur", rest: 0.02, at: (pull) => pull / 10, value: pixels, part: { id: "blur", place: "inside", style: cover } }),
  fade: () => ({ property: "opacity", rest: 0.001, at: (pull) => 1 - Math.min(pull / 100, 1), value: (value) => ({ kind: "number", value }) }),
  // The title may not get wider than its place.
  magnify({ extent = gap("The height of the title's place at rest is not known"), sizes }) {
    const most = Math.min(Math.max(widthOf(sizes, "container") / widthOf(sizes, "content"), 1), 1.1);
    return { property: "transform", rest: 0.0002, at: (pull) => Math.min(1 + (0.03 * pull) / extent, most), value: (scale) => transform({ scale: { x: scale, y: scale } }) };
  },
};

/** The animations of the part of the bar that the fact names by its `role`, while `spec` brings
 * the scroller back. */
export function pulledBarMotion(platform, rule, given, fact) {
  const values = argumentsOf(rule, given);
  const effects = rule.pulled[fact.role] ?? gap("The part of the bar is not known", fact.role);
  const modes = values[rule.modes];
  if (modes === false) return [];
  const chosen = (mode) => mode === true || (Array.isArray(modes) && modes.some((one) => String(one).endsWith(`.${mode}`)));
  if (!isRecord(fact.spec)) gap("How the scroller comes back is known only in playback");
  const { at } = movementOf(platform, fact.spec);
  const pull = (time) => Math.max(-at(time), 0);
  return Object.entries(effects).filter(([, mode]) => chosen(mode)).flatMap(([name]) => {
    const effect = EFFECTS[name](fact);
    const { timing, frames } = sampled({ at: (time) => effect.at(pull(time)), end: effect.at(0) }, effect.rest);
    // A title that fills its place stays as it is.
    if (!timing.durationMs) return [];
    return [{
      trigger: fact.trigger ?? { kind: "gesture" },
      ...(effect.part ? { part: effect.part } : {}),
      timing: { ...timing, fill: "none" },
      tracks: [{ property: effect.property, keyframes: frames.map(({ offset, value }) => ({ offset, value: effect.value(value) })) }],
    }];
  });
}
