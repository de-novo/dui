// Draws the cases of value-cases/ with Apple's own toolkits: small trees that set one native
// input each, for the values of the model that no browser can show. The UIKit host runs under
// Mac Catalyst without a simulator. Opt-in: it needs a Mac with Xcode. The pictures stay in
// target/uikit-values; compare them with
//   node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host uikit-values
//
//   node scripts/platforms/value-cases.mjs [--only a,b]
// writes the tools and the names of the cases to rules/controls/measured/uikit-values.v1.json.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { format } from "./appkit-controls.mjs";
import { build, toolchain } from "./uikit-controls.mjs";
import { cases } from "./value-cases/index.mjs";
import { pictures } from "./value-cases/pictures.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const HOST = path("scripts/platforms/value-host/");
const OUTPUT = path("target/uikit-values/");
const only = process.argv.includes("--only") ? ["--only", process.argv[process.argv.indexOf("--only") + 1]] : [];

mkdirSync(`${OUTPUT}given`, { recursive: true });
for (const [name, bytes] of Object.entries(pictures)) writeFileSync(`${OUTPUT}given/${name}.png`, bytes);
writeFileSync(`${OUTPUT}cases.json`, JSON.stringify(cases.uikit));
const host = build("uikit-values", [...readdirSync(HOST).map((name) => HOST + name), path("scripts/platforms/uikit-host/Capture.swift")]);
execFileSync(host, [OUTPUT, ...only], { stdio: "inherit" });
if (!only.length) {
  const system = JSON.parse(readFileSync(`${OUTPUT}system.json`, "utf8"));
  const document = {
    schemaVersion: 1,
    source: `Drawn by scripts/platforms/value-host under Mac Catalyst with the iPad idiom, ${toolchain()}`,
    system,
    cases: Object.fromEntries(Object.entries(cases.uikit).map(([name, { size, gap }]) => [name, { size, ...(gap ? { gap } : {}) }])),
  };
  writeFileSync(path("rules/controls/measured/uikit-values.v1.json"), format(document));
}
console.log(`${Object.keys(cases.uikit).length} cases`);
