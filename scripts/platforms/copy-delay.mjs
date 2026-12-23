// Records when the copies of a CAReplicatorLayer play an animation of its content
// (copy-delay.swift) in fixtures/native-motion/copy-delay.json. It needs a Mac with Xcode, and
// shows nothing.
//
//   node scripts/platforms/copy-delay.mjs --write
import { execFileSync } from "node:child_process";
import { path, writeRows } from "./motion-host.mjs";
import { build, toolchain } from "./uikit-controls.mjs";

const measured = execFileSync(build("copy-delay", [path("scripts/platforms/copy-delay.swift")]), [], { encoding: "utf8" });
const { times, rows } = JSON.parse(measured);
const source = `Measured by scripts/platforms/copy-delay.swift under Mac Catalyst, ${toolchain()}. A square fades from 0.2 to 0.8 in a second and shows wholly without the animation. at: the share of each copy that shows, at each of the times in ms after the animation begins.`;
if (process.argv.includes("--write")) writeRows(path("fixtures/native-motion/copy-delay.json"), source, { rows }, { times });
console.log(`${rows.length} cases`);
