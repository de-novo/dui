// Records how the colors of the UIKit look change in an app with a tint of its own, in
// rules/controls/measured/uikit-tints.v1.json: the UIKit host draws its cases with the tint on
// the window (`UIView.tintColor`) and on its SwiftUI views (`View.tint(_:)`), and the look is
// built from those pictures. Every case is drawn with the first tint. The colors that are more
// than the tint laid over another color, on glass and in gray, are drawn with several more.
//
//   node scripts/platforms/uikit-tints.mjs            measure and compare with the file
//   node scripts/platforms/uikit-tints.mjs --write    measure and record
//   … --host UIKIT-HOST                               with a host that is built already
//
// The pictures of the first tint stay in target/uikit-host-seeded, where
// compare-platform-pictures.mjs --host uikit --seed #2e7d32 reads them.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { compact, record, swiftSources } from "./appkit-controls.mjs";
import { build, toolchain } from "./uikit-controls.mjs";
import { table } from "./uikit-look.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const read = (file) => JSON.parse(readFileSync(path(file), "utf8"));
const OUTPUT = path("rules/controls/measured/uikit-tints.v1.json");
const FIRST = "#2e7d32";
const MORE = ["#000000", "#808080", "#ffffff", "#ff0000", "#00ff00", "#0000ff", "#808000", "#ff9500", "#ffcc00"];
/// The cases with glass or a gray that comes from the tint.
const SOME = ["button.prominent-glass", "segmented-control"];
const INACTIVE = /Inactive$/;

const option = (name) => (process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : undefined);

/// The facts of the cases drawn with a tint, in the form of the measured file.
function drawn(host, tint, only) {
  const target = path(tint === FIRST ? "target/uikit-host-seeded/" : `target/uikit-host-seeded/${tint.slice(1)}/`);
  mkdirSync(target, { recursive: true });
  execFileSync(host, [target, "--scales", only ? "2" : "1,2", "--tint", tint, ...(only ? ["--only", only.join(",")] : [])], { maxBuffer: 1 << 28 });
  const facts = JSON.parse(readFileSync(`${target}facts.json`, "utf8"));
  const found = { colors: facts.colors, cases: compact({ cases: Object.entries(facts.cases).map(([id, value]) => ({ id, ...value })) }) };
  if (!only) writeFileSync(`${target}measured.v1.json`, JSON.stringify({ ...facts, cases: found.cases }));
  return found;
}

/// The colors of the look that the tint changes. A color that an inactive window leaves alone has
/// no twin for it in the look, so the twin of the usual look is the color itself.
function changed(measured, panels, { colors: { tintColor }, cases }) {
  const usual = table(measured, panels).colors;
  const own = table({ ...measured, colors: { ...measured.colors, tintColor }, cases: { ...measured.cases, ...cases } }, panels).colors;
  const pairs = Object.entries(usual).map(([token, { light, dark }]) => {
    const now = own[token] ?? own[token.replace(INACTIVE, "")];
    return [token, now.light === light && now.dark === dark ? undefined : { light: now.light, dark: now.dark }];
  });
  return Object.fromEntries(pairs.filter(([, pair]) => pair));
}

const host = option("--host") ?? build("uikit-host", swiftSources(path("scripts/platforms/uikit-host/")));
const [measured, panels] = ["uikit", "ios-panels"].map((name) => read(`rules/controls/measured/${name}.v1.json`));
record("uikit tints", OUTPUT, {
  schemaVersion: 1,
  source: `Measured by scripts/platforms/uikit-tints.mjs under Mac Catalyst with the iPad idiom, ${toolchain()}`,
  cases: Object.fromEntries([[FIRST], ...MORE.map((tint) => [tint, SOME])].map(([tint, only]) => [tint, changed(measured, panels, drawn(host, tint, only))])),
});
