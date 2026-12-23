// Content too long for its box that runs past it, followed by a copy of itself. The target is
// the node around the content, inside the box that cuts it: `repeatedCopies` draws its children
// once more, and both move together. The widths decide how far and how long it runs.
import { argumentsOf, gap, isRecord, numberOf } from "./motion-table.mjs";
import { transform } from "./motion-tracks.mjs";

const px = (value) => ({ kind: "length", value, unit: "px" });
const constant = (property, value) => ({ property, discrete: true, keyframes: [0, 1].map((offset) => ({ offset, value })) });
const moved = (x) => transform({ translate: { x: { value: x, unit: "px" }, y: { value: 0, unit: "px" } } });

const widthOf = (sizes, name) => (Number.isFinite(sizes?.[name]) ? sizes[name] : gap("The distance and the time follow from the widths of the content and its box", name));

function spaceOf(platform, given, box) {
  const { fraction, spacing } = isRecord(given) ? (given.arguments ?? {}) : { spacing: given };
  return Number.isFinite(fraction) ? fraction * box : numberOf(platform, spacing, "spacing");
}

/** The wait at the start: its own length, or that of the other waits unless the marquee
 * starts at once. */
function firstWait(platform, { start, mode, atOnce }, values, pause) {
  if (values[start] !== undefined) return numberOf(platform, values[start], start);
  return mode && String(values[mode]).endsWith(atOnce) ? 0 : pause;
}

/** The rounds of a marquee: a wait before or after each run at a constant speed. */
export function marqueeMotion(platform, rule, given, { sizes, trigger }, rtl) {
  const values = argumentsOf(rule, given);
  const { marquee } = rule;
  const read = (name) => numberOf(platform, values[marquee[name]] ?? marquee[name], name);
  const [content, box] = [widthOf(sizes, "content"), widthOf(sizes, "box")];
  const rounds = read("rounds");
  if (content <= box || rounds === 0) return [];
  const space = spaceOf(platform, values[marquee.spacing] ?? marquee.spacing, box);
  const way = content + (marquee.whole ? Math.round(space) : space);
  const speed = read("speed");
  const run = marquee.whole ? Math.ceil(way / (Math.abs(speed) / 1000)) : way / (Math.abs(speed) / 1000);
  const pause = read("pause");
  const durationMs = pause + run;
  // In a box that reads from the right, and at a negative speed, it runs the other way.
  const side = speed < 0 === !!rtl ? -1 : 1;
  const end = moved(side * way);
  const before = marquee.waits === "before";
  const turn = before ? { offset: pause / durationMs, value: moved(0) } : { offset: run / durationMs, value: end };
  const keyframes = [{ offset: 0, value: moved(0) }, turn, { offset: 1, value: end }].filter(({ offset }, index) => index !== 1 || (offset > 0 && offset < 1));
  const delayMs = before ? firstWait(platform, marquee, values, pause) - pause : 0;
  return [
    {
      ...(trigger ? { trigger } : {}),
      timing: { durationMs, ...(delayMs ? { delayMs } : {}), iterations: rounds === Infinity || rounds < 0 ? "infinite" : rounds, fill: "none" },
      tracks: [
        { property: "transform", part: "translate", keyframes: keyframes.map((frame) => ({ ...frame, composition: "accumulate" })) },
        constant("repeatedCopies", { kind: "number", value: 2 }),
        constant("repeatedCopyOffsetX", px(-side * way)),
      ],
    },
  ];
}
