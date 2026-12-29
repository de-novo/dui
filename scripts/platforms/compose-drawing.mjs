// Pictures that a Compose application makes of its own drawing and draws again, proved by the
// Compose host: each case is what a recorder writes for its calls (docs/en/source-model.md, Drawings), the host draws
// the case with the application's own calls and replays the commands they convert to
// (DrawnBitmaps.kt), and the two pictures must be the same. The record is
// fixtures/native-drawing/compose-bitmaps.json. Opt-in, with the variables of compose-controls.mjs:
//
//   DUI_GRADLE=… JAVA_HOME=… node scripts/platforms/compose-drawing.mjs [--write]
import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { readPng, rgbaPixels } from "../../adapters/render-gpui/scripts/png.mjs";
import * as compose from "./compose-controls.mjs";
import { convertDrawing } from "../../adapters/native-map/rust.mts";

const path = (relative) => fileURLToPath(new URL("../../" + relative, import.meta.url));
const RECORD = path("fixtures/native-drawing/compose-bitmaps.json");
export const SIZE = { width: 48, height: 32 };

const call = (name, value) => ({ platform: "Compose", path: `androidx.compose.ui.graphics.${name}`, value });
const rect = (left, top, right, bottom) => ({ left, top, right, bottom });

/** The facts of the bitmap of the cases: a red rectangle 40 by 20 with a blue circle at its right,
 * drawn into once at one pixel a unit. */
const BITMAP = {
  facts: [
    call("Canvas.drawRect", { rect: rect(0, 0, 40, 20), paint: { color: "#ff0000ff" } }),
    call("Canvas.drawCircle", { center: { x: 30, y: 10 }, radius: 8, paint: { color: "#0000ffff" } }),
  ],
  width: 40,
  height: 20,
  pixelsPerUnit: 1,
};

/** What the recorder writes for each case of DrawnBitmaps.kt. */
export const CASES = {
  bitmap: [call("Canvas.drawImage", { drawing: BITMAP, point: { x: 4, y: 6 }, paint: {} })],
  "bitmap-scaled": [call("Canvas.drawImageRect", { drawing: BITMAP, rect: rect(0, 0, 48, 32), sourceRect: rect(0, 0, 40, 20), paint: {} })],
  "layer-bitmap": [
    call("Canvas.drawImage", {
      drawing: { facts: [call("drawscope.DrawScope.drawRect", { rect: rect(2, 2, 28, 14), paint: { color: "#0000ffff" } })], width: 30, height: 16, pixelsPerUnit: 1 },
      point: { x: 8, y: 4 },
      paint: {},
    }),
  ],
  decoded: [call("Canvas.drawImage", { asset: "decoded.png", point: { x: 2, y: 3 }, paint: {} })],
};

const TAU = 2 * Math.PI;

/** The path tokens of a replay line, for the segments these cases have. */
function tokens(segments) {
  return segments.flatMap((segment) => {
    switch (segment.kind) {
      case "move":
        return ["M", segment.x, segment.y];
      case "line":
        return ["L", segment.x, segment.y];
      case "close":
        return ["Z"];
      case "arc":
        if (segment.rx === segment.ry && segment.start === 0 && segment.end === TAU) return ["O", segment.cx, segment.cy, segment.rx];
        throw new Error("the replay draws whole circles only");
      default:
        throw new Error(`the replay has no segment ${segment.kind}`);
    }
  });
}

/** The replay lines of commands. */
function lines(commands) {
  return commands.flatMap((command) => {
    if (command.op === "fill" && command.paint.source.kind === "color" && command.paint.opacity === 1 && command.paint.blend === "source-over") {
      const [, rgb, alpha] = command.paint.source.color.match(/^#([0-9a-f]{6})([0-9a-f]{2})$/);
      return [["fill", alpha + rgb, ...tokens(command.path.segments)].join(" ")];
    }
    if (command.op === "image" && command.image.kind === "drawing") {
      const { drawing, pixelsPerUnit = 1 } = command.image;
      const width = command.width ?? drawing.width;
      const height = command.height ?? drawing.height;
      return [`image ${command.x} ${command.y} ${width} ${height} ${drawing.width} ${drawing.height} ${pixelsPerUnit}`, ...lines(drawing.commands), "end"];
    }
    if (command.op === "image" && command.image.kind === "asset") return [`asset ${command.x} ${command.y} ${command.image.asset}`];
    throw new Error(`the replay has no command ${command.op}`);
  });
}

/** The converted commands of each case. */
export const converted = () => Object.fromEntries(Object.entries(CASES).map(([name, facts]) => [name, convertDrawing(facts, SIZE).commands]));

/** How many pixels of two pictures differ at all. */
function different(one, other) {
  const [a, b] = [rgbaPixels(one), rgbaPixels(other)];
  let count = 0;
  for (let index = 0; index < a.length; index += 4) {
    if ([0, 1, 2, 3].some((part) => a[index + part] !== b[index + part])) count += 1;
  }
  return count;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const out = path("target/compose-host/bitmaps");
  mkdirSync(out, { recursive: true });
  const commands = converted();
  const blocks = Object.entries(commands).map(([name, list]) => [name, ...lines(list)].join("\n"));
  const file = join(out, "commands.txt");
  writeFileSync(file, blocks.join("\n\n") + "\n");
  execFileSync(join(process.env.JAVA_HOME, "bin/java"), ["-cp", compose.build(compose.gradle()), "DrawnBitmapsKt", file, out], { stdio: "inherit" });
  const cases = Object.fromEntries(Object.keys(CASES).map((name) => {
    const [own, replayed] = ["own", "replayed"].map((side) => readPng(join(out, `${name}-${side}.png`)));
    return [name, { facts: CASES[name], commands: commands[name], differentPixels: different(own, replayed) }];
  }));
  for (const [name, { differentPixels }] of Object.entries(cases)) console.log(`${name}: ${differentPixels} pixels differ`);
  if (process.argv.includes("--write")) {
    mkdirSync(path("fixtures/native-drawing"), { recursive: true });
    writeFileSync(RECORD, JSON.stringify({ source: `${compose.source()}, DrawnBitmapsKt`, size: SIZE, cases }, null, 1) + "\n");
  }
}
