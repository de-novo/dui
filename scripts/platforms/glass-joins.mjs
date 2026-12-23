// Records the outlines of close glass pieces (glass-joins.swift) in
// fixtures/native-glass/joins.json. It needs a Mac with Xcode, and no simulator.
//
//   node scripts/platforms/glass-joins.mjs --write
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const path = (name) => fileURLToPath(new URL(`../../${name}`, import.meta.url));
const FIXTURE = path("fixtures/native-glass/joins.json");

/** What the host recorded. */
export const recorded = () => JSON.parse(readFileSync(FIXTURE, "utf8"));

/** The signed distance from a rounded box, and the direction in which it grows. */
export function distance([x, y, width, height, radius], [px, py]) {
  const [dx, dy] = [px - x - width / 2, py - y - height / 2];
  const [qx, qy] = [Math.abs(dx) - width / 2 + radius, Math.abs(dy) - height / 2 + radius];
  const [outX, outY] = [Math.max(qx, 0), Math.max(qy, 0)];
  const length = Math.hypot(outX, outY);
  const away = length > 0 ? [outX / length, outY / length] : qx > qy ? [1, 0] : [0, 1];
  return { value: length + Math.min(Math.max(qx, qy), 0) - radius, away: [away[0] * Math.sign(dx), away[1] * Math.sign(dy)] };
}

/** The distance from two pieces that join: the quadratic smooth minimum of both distances. It
 * reaches as far as `spacing` where the edges face each other, half as far at a right angle, and
 * not at all where they run the same way. */
export function joined(first, second, spacing) {
  const dot = first.away[0] * second.away[0] + first.away[1] * second.away[1];
  const reach = (spacing * (1 - dot)) / 2;
  const share = reach > 0 ? Math.max(0, 1 - Math.abs(first.value - second.value) / reach) : 0;
  return Math.min(first.value, second.value) - (share * share * reach) / 4;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { build, toolchain } = await import("./uikit-controls.mjs");
  const cases = JSON.parse(execFileSync(build("glass-joins", [path("scripts/platforms/glass-joins.swift")]), [], { encoding: "utf8", maxBuffer: 1 << 26 }));
  const source = `Measured by scripts/platforms/glass-joins.swift under Mac Catalyst, ${toolchain()}. pieces: x y width height radius; outline: x and the first y of the glass, in points.`;
  const lines = cases.map((one) => `    ${JSON.stringify(one)}`).join(",\n");
  if (process.argv.includes("--write")) writeFileSync(FIXTURE, `{\n  "source": ${JSON.stringify(source)},\n  "cases": [\n${lines}\n  ]\n}\n`);
  console.log(`${cases.length} cases`);
}
