// Records how the colors of the UIKit look change in an app with a tint of its own, in
// rules/controls/measured/uikit-tints.v1.json: the UIKit host draws its cases with the tint on
// the window (`UIView.tintColor`) and on its SwiftUI views (`View.tint(_:)`), and the look is
// built from those pictures, as an iPhone and as Mac Catalyst draws them. Every case is drawn with the first tint. The colors that are more
// than the tint laid over another color, on glass and in gray, are drawn with several more.
//
//   node scripts/platforms/uikit-tints.mjs            measure and compare with the file
//   node scripts/platforms/uikit-tints.mjs --write    measure and record
//   … --host UIKIT-HOST                               with a Catalyst host that is built already
//
// The pictures of the first tint stay in target/uikit-host-seeded and target/uikit-phone-seeded,
// where compare-platform-pictures.mjs --host uikit (or uikit-phone) --seed #2e7d32 reads them.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { compact, record, swiftSources } from "./appkit-controls.mjs";
import { changed } from "../../target/look-tools/look-facts.cjs";
import { build, toolchain } from "./uikit-controls.mjs";
import { measuredFiles, table } from "./uikit-look.mjs";
import { drawn as drawnOnPhone, phoneHost } from "./uikit-phone.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const OUTPUT = path("rules/controls/measured/uikit-tints.v1.json");
const FIRST = "#2e7d32";
const MORE = ["#000000", "#808080", "#ffffff", "#ff0000", "#00ff00", "#0000ff", "#808000", "#ff9500", "#ffcc00"];
/// The cases with glass or a gray that comes from the tint.
const SOME = ["button.prominent-glass", "segmented-control"];

const option = (name) => (process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : undefined);

/// Where the pictures of a tint go.
const folderOf = (host, tint) => path(`target/${host}-seeded/${tint === FIRST ? "" : `${tint.slice(1)}/`}`);

/// The facts of the cases that Mac Catalyst draws with a tint, in the form of the measured file.
function drawn(host, tint, only) {
  const target = folderOf("uikit-host", tint);
  mkdirSync(target, { recursive: true });
  execFileSync(host, [target, "--scales", only ? "2" : "1,2", "--tint", tint, ...(only ? ["--only", only.join(",")] : [])], { maxBuffer: 1 << 28 });
  const facts = JSON.parse(readFileSync(`${target}facts.json`, "utf8"));
  const found = { colors: facts.colors, cases: compact({ cases: Object.entries(facts.cases).map(([id, value]) => ({ id, ...value })) }) };
  if (!only) writeFileSync(`${target}measured.v1.json`, JSON.stringify({ ...facts, cases: found.cases }));
  return found;
}

/// The same of an iPhone.
async function phoneDrawn(host, tint, only) {
  const target = folderOf("uikit-phone", tint);
  const found = await drawnOnPhone(host, target, { only, tint });
  if (!only) writeFileSync(`${target}measured.v1.json`, JSON.stringify(found));
  return found;
}

/// A measured file with the cases and the tint of a drawing in its place.
const tinted = (measured, { colors: { tintColor }, cases }) => ({ ...measured, colors: { ...measured.colors, tintColor }, cases: { ...measured.cases, ...cases } });

/// The colors of the look that the tint changes.
const changes = ({ mac, phone, panels }, own) => changed(table({ mac, phone, panels }).colors, table({ mac: tinted(mac, own.mac), phone: tinted(phone, own.phone), panels }).colors);

const hosts = { mac: option("--host") ?? build("uikit-host", swiftSources(path("scripts/platforms/uikit-host/"))), phone: phoneHost() };
const files = measuredFiles();
const cases = {};
for (const [tint, only] of [[FIRST], ...MORE.map((one) => [one, SOME])]) {
  cases[tint] = changes(files, { mac: drawn(hosts.mac, tint, only), phone: await phoneDrawn(hosts.phone, tint, only) });
}
record("uikit tints", OUTPUT, {
  schemaVersion: 1,
  source: `Measured by scripts/platforms/uikit-tints.mjs in the runtime of an iPhone and under Mac Catalyst with the iPad idiom, ${toolchain()}`,
  cases,
});
