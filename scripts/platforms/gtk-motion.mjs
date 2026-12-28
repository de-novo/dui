// How GTK's own animations move, from what scripts/platforms/gtk-host/motion.py saw.
//
//   node scripts/platforms/gtk-motion.mjs [OUT] --write
//
// OUT (default target/gtk-host) holds `motion.json`: after each frame of an animation of one
// second, where the pixels of the two pages lay. Each value that changed is compared with the
// standard easing curves; the nearest is recorded in rules/controls/measured/gtk-motion.v1.json
// with how far it was off, in points or in steps of 255. The start of the animation is free: GTK
// takes the time of a frame for it, not that of the call.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { round } from "../../target/look-tools/look-facts.cjs";

const path = (name) => fileURLToPath(new URL(`../../${name}`, import.meta.url));
const FACTS = path("rules/controls/measured/gtk-motion.v1.json");

const power = (exponent) => ({
  [`ease-in-${exponent}`]: (at) => at ** exponent,
  [`ease-out-${exponent}`]: (at) => 1 - (1 - at) ** exponent,
  [`ease-in-out-${exponent}`]: (at) => (at < 0.5 ? (2 * at) ** exponent / 2 : 1 - (2 - 2 * at) ** exponent / 2),
});
/** The easings by name: `ease-out-3` is the cube of the time that is left, taken from one. */
const EASINGS = { linear: (at) => at, ...power(2), ...power(3), ...power(4), ...power(5), "ease-out-sine": (at) => Math.sin((at * Math.PI) / 2) };
const FIRST_FRAMES = Array.from({ length: 121 }, (_, at) => at / 2 - 40);

/** The farthest any sample lies from a curve that starts at the best moment. */
function distance(samples, curve, duration, limit) {
  const [from, to] = [samples[0].value, samples.at(-1).value];
  let best = limit;
  for (const shift of FIRST_FRAMES) {
    const start = samples[0].at + shift;
    let error = 0;
    for (const { at, value } of samples) {
      const share = Math.min(Math.max((at - start) / duration, 0), 1);
      error = Math.max(error, Math.abs(from + (to - from) * curve(share) - value));
      if (error >= best) break;
    }
    best = Math.min(best, error);
  }
  return best;
}

/** The one easing and duration that all of these series follow best, each from its first to its
 * last value, and the farthest any sample lies from it. */
export function fit(series, durations) {
  let best = { off: Infinity };
  for (const duration of durations)
    for (const [easing, curve] of Object.entries(EASINGS)) {
      const off = Math.max(...series.map((samples) => distance(samples, curve, duration, best.off)));
      if (off < best.off) best = { easing, duration, off };
    }
  return { ...best, off: round(best.off) };
}

const PAGES = { first: 0, second: 255 };
/** Where a page begins on a line, from the first piece that shows it. */
const originOf = (pieces, page) => {
  const piece = pieces.find((one) => one[3] === page);
  return piece && piece[0] - piece[2];
};

/** What one sample shows, by name. A page that is out of sight has no place, and neither has one
 * too faint to read its colors. */
function seen({ size, row, column }, room) {
  const found = { width: size[0], height: size[1] };
  const middle = column.find(([at, count]) => at <= room[1] / 2 && at + count > room[1] / 2) ?? column[0] ?? row[0];
  if (middle) found.opacity = middle[4];
  if (!middle || middle[4] < CLEAR) return found;
  for (const [name, page] of Object.entries(PAGES)) {
    found[`${name} x`] = originOf(row, page);
    found[`${name} y`] = originOf(column, page);
  }
  return { ...found, page: middle[3] };
}

const CLEAR = 200;
// Bytes and points: a change of less is rounding.
const STILL = 2;

const seriesOf = (all, name) => all.filter((one) => one[name] !== undefined).map((one) => ({ at: one.at, value: one[name] }));

/** The named values that change during an animation, each with its easing. */
function movesOf(all, names, duration) {
  const moves = {};
  for (const name of names) {
    const samples = seriesOf(all, name);
    if (!samples.length) continue;
    const [from, to] = [samples[0].value, samples.at(-1).value];
    if (Math.abs(to - from) <= STILL) continue;
    const { easing, off } = fit([samples], [duration]);
    moves[name] = { from, to, easing, off };
  }
  return moves;
}

/** The edge of the revealer at which its child stays while the size changes. */
function heldAt(all, axis, size, whole) {
  const samples = all.filter((one) => one[`first ${axis}`] !== undefined);
  const edges = { start: () => 0, end: (one) => one[size] - whole };
  return Object.keys(edges).find((edge) => samples.every((one) => Math.abs(one[`first ${axis}`] - edges[edge](one)) <= STILL));
}

/** GTK turns these in depth. The renderer of the host draws no such turn. */
const DEEP = /^(swing|rotate)/;
const flat = (cases) => Object.entries(cases).filter(([name]) => !DEEP.test(name));
const readAll = (samples, room) => samples.map((sample) => ({ at: sample.at, ...seen(sample, room) }));

function revealers(cases, { size, duration }) {
  const facts = {};
  for (const [name, { samples }] of flat(cases)) {
    const all = readAll(samples, size);
    const moves = movesOf(all, ["width", "height", "opacity"], duration);
    if (moves.width) moves.width.held = heldAt(all, "x", "width", size[0]);
    if (moves.height) moves.height.held = heldAt(all, "y", "height", size[1]);
    facts[name] = moves;
  }
  return facts;
}

function stacks(cases, { size, duration }) {
  const facts = {};
  for (const [name, { samples }] of flat(cases)) {
    const all = readAll(samples, size);
    // The places of the pages follow the size where that changes too.
    const places = name.endsWith("-size") ? [] : ["first x", "first y", "second x", "second y"];
    const moves = movesOf(all, ["width", "height", ...places], duration);
    // What the middle shows is a blend of the two pages only while neither moves.
    facts[name] = Object.keys(moves).length || name.endsWith("-size") ? moves : movesOf(all, ["page"], duration);
  }
  return facts;
}

/** The middle of the white knob of a switch in each sample. */
const knobs = ({ samples }) =>
  samples.flatMap(({ at, row }) => {
    let before = 0;
    for (const [color, count] of row) {
      if (color === "ffffffff") return [{ at, value: before + count / 2 }];
      before += count;
    }
    return [];
  });

/** How long the arc of the spinner takes for a turn: the slope of its first end over time. */
function spinnerTurn({ samples }) {
  const steps = samples[0].turn.length || samples.at(-1).turn.length;
  const ends = samples.flatMap(({ at, turn }) => {
    const strong = Math.max(...turn) * 0.6;
    const first = turn.findIndex((ink, place) => ink > strong && turn[(place + steps - 1) % steps] <= strong);
    return turn.length && Math.max(...turn) > 128 && first >= 0 ? [{ at, first, length: turn.filter((ink) => ink > strong).length }] : [];
  });
  let turns = 0;
  const line = ends.map(({ at, first }, index) => {
    if (index && first < ends[index - 1].first) turns += 1;
    return [at - ends[0].at, turns + first / steps];
  });
  const mean = (values) => values.reduce((sum, value) => sum + value, 0) / values.length;
  const [middle, height] = [mean(line.map(([at]) => at)), mean(line.map(([, turn]) => turn))];
  const slope = mean(line.map(([at, turn]) => (at - middle) * (turn - height))) / mean(line.map(([at]) => (at - middle) ** 2));
  const off = Math.max(...line.map(([at, turn]) => Math.abs(height + slope * (at - middle) - turn)));
  return { turnMs: Math.round(1 / slope), arc: round(mean(ends.map(({ length }) => length)) / steps), off: round(off) };
}

function main() {
  const dir = process.argv.slice(2).find((one) => !one.startsWith("--")) ?? path("target/gtk-host");
  const seenByHost = JSON.parse(readFileSync(`${dir}/motion.json`, "utf8"));
  const facts = { schemaVersion: 1, defaults: seenByHost.defaults, size: seenByHost.size, duration: seenByHost.duration };
  facts.revealer = revealers(seenByHost.revealer, seenByHost);
  facts.stack = stacks(seenByHost.stack, seenByHost);
  facts.switch = fit(Object.values(seenByHost.switch).map(knobs), Array.from({ length: 16 }, (_, at) => (at + 1) * 25));
  facts.spinner = spinnerTurn(seenByHost.spinner.spinning);
  const text = JSON.stringify(facts, null, 1).replace(/\{\n\s+"from"[^}]*\}/g, (move) => move.replace(/\n\s*/g, " ")) + "\n";
  if (process.argv.includes("--write")) writeFileSync(FACTS, text);
  else process.stdout.write(text);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
