// Builds the AppKit motion host (scripts/platforms/appkit-motion-host) and writes down what
// AppKit and Core Animation show on a Mac. Most cases are those of UIKit: `same` names the ones
// that look alike to the last digit, and only the others have rows of their own. Opt-in: it needs
// a Mac with Xcode. Its windows are never shown on a screen.
//
//   node scripts/platforms/appkit-motion.mjs           everything
//   node scripts/platforms/appkit-motion.mjs views     one group
import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { clock, path, read, shownBy, sourcesOf, writeRows } from "./motion-host.mjs";
import { toolchain } from "./uikit-controls.mjs";

const FIXTURE = path("fixtures/native-motion/appkit-motion.json");
const TARGET = path("target/appkit-motion-host/");
/** The groups of UIKit's cases that run here as they are, with their fixtures. */
const ALIKE = { layers: "uikit-layers", tracks: "swiftui-tracks", contents: "swiftui-contents", customs: "swiftui-customs", glass: "swiftui-glass", texts: "swiftui-texts", scrolls: "swiftui-scrolls" };
const NEAR = 1e-4;
/** Where a color is summed up over a glyph, one step of a pixel's shade makes this much. */
const SHADES = { texts: 0.11 };
/** The groups whose host holds the time. */
const HELD = new Set(["texts"]);

function build() {
  mkdirSync(TARGET, { recursive: true });
  const host = TARGET + "host";
  execFileSync("xcrun", ["--sdk", "macosx", "swiftc", "-O", "-target", "arm64-apple-macos26.0", ...sourcesOf("appkit-motion-host"), "-o", host], { stdio: ["ignore", "ignore", "inherit"] });
  return host;
}

/** Whether two recordings are the same, numbers up to `near`. */
function alike(one, other, near) {
  if (typeof one === "number" && typeof other === "number") return Math.abs(one - other) <= near;
  if (typeof one !== "object" || typeof other !== "object" || !one || !other) return one === other;
  const names = new Set([...Object.keys(one), ...Object.keys(other)]);
  return [...names].every((name) => name in one && name in other && alike(one[name], other[name], near));
}

const host = build();
const { source: _, same, ...own } = read(FIXTURE);
const chosen = process.argv.slice(2);
const isChosen = (group) => !chosen.length || chosen.includes(group);

for (const [group, file] of Object.entries(ALIKE).filter(([group]) => isChosen(group))) {
  const { rows } = read(path(`fixtures/native-motion/${file}.json`));
  const found = await shownBy(host, group, rows, { folder: TARGET, held: HELD.has(group) && clock("arm64-apple-macos26.0", TARGET) });
  const other = rows.filter(({ at }, index) => !alike(at, found[index].at, SHADES[group] ?? NEAR));
  if (other.length) throw new Error(`AppKit shows something else for ${other.map(({ name }) => name).join(", ")}`);
  same[group] = rows.length;
}
for (const group of Object.keys(own).filter(isChosen)) {
  // One host at a time looks at what goes by the time of the machine.
  const found = await shownBy(host, group, own[group], { folder: TARGET, alone: ["clocks", "popovers"].includes(group) });
  own[group] = own[group].map((row, index) => ({ ...row, at: found[index].at }));
}
writeRows(FIXTURE, `Measured by scripts/platforms/appkit-motion-host, ${toolchain()}`, own, { same });
