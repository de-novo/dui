// Draws the cases of value-cases/ with Apple's own toolkits: small trees that set one native
// input each, for the values of the model that no browser can show. The UIKit host runs under
// Mac Catalyst without a simulator, the AppKit host as a tool. Opt-in: it needs a Mac with
// Xcode. The pictures stay in target/uikit-values and target/appkit-values; compare them with
//   node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host uikit-values
//
//   node scripts/platforms/value-cases.mjs [--iphone] [--only a,b]
// writes the tools and the names of the cases to rules/controls/measured/uikit-values.v1.json
// and appkit-values.v1.json. With --iphone it draws only the cases of an iPhone, on a simulator
// (iphone-values.mjs), and writes iphone-values.v1.json.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { format } from "./appkit-controls.mjs";
import * as iphone from "./iphone-values.mjs";
import { build, toolchain } from "./uikit-controls.mjs";
import { cases } from "./value-cases/index.mjs";
import { pictures } from "./value-cases/pictures.mjs";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const swift = (folder) => readdirSync(path(`scripts/platforms/${folder}/`)).filter((name) => name.endsWith(".swift")).map((name) => path(`scripts/platforms/${folder}/${name}`));
const taken = (folder, names) => names.map((name) => path(`scripts/platforms/${folder}/${name}.swift`));
const only = process.argv.includes("--only") ? ["--only", process.argv[process.argv.indexOf("--only") + 1]] : [];

/// An executable of AppKit, which needs no bundle: it never becomes an application on screen.
function tool(name, sources) {
  const executable = path(`target/${name}/host`);
  execFileSync("xcrun", ["--sdk", "macosx", "swiftc", "-O", "-target", "arm64-apple-macos26.0", ...sources, "-o", executable], { stdio: "inherit" });
  return executable;
}

const start = (executable, args) => execFileSync(executable, args, { stdio: "inherit" });
const ofUIKit = () => [...swift("value-host"), ...swift("value-shared"), ...taken("uikit-host", ["Capture"])];
const macs = {
  uikit: {
    draw: (args) => start(build("uikit-values", ofUIKit()), args),
    source: "scripts/platforms/value-host under Mac Catalyst with the iPad idiom",
  },
  appkit: {
    draw: (args) => start(tool("appkit-values", [...swift("appkit-value-host"), ...swift("value-shared"), ...swift("host-shared"), ...taken("appkit-host", ["Capture", "Facts", "Layers", "Staged"])]), args),
    source: "scripts/platforms/appkit-value-host",
  },
};

const phone = {
  iphone: {
    draw: (args) => iphone.draw(iphone.build(ofUIKit()), args),
    source: "scripts/platforms/value-host on a simulated iPhone SE",
  },
};

for (const [name, host] of Object.entries(process.argv.includes("--iphone") ? phone : macs)) {
  const output = path(`target/${name}-values/`);
  mkdirSync(`${output}given`, { recursive: true });
  for (const [picture, bytes] of Object.entries(pictures)) writeFileSync(`${output}given/${picture}.png`, bytes);
  writeFileSync(`${output}cases.json`, JSON.stringify(cases[name]));
  host.draw([output, ...only]);
  if (!only.length) record(name, host.source, JSON.parse(readFileSync(`${output}system.json`, "utf8")));
  console.log(`${Object.keys(cases[name]).length} cases of ${name}`);
}

function record(name, source, system) {
  const document = {
    schemaVersion: 1,
    source: `Drawn by ${source}, ${toolchain()}`,
    system,
    cases: Object.fromEntries(Object.entries(cases[name]).map(([id, { size, gap }]) => [id, { size, ...(gap ? { gap } : {}) }])),
  };
  writeFileSync(path(`rules/controls/measured/${name}-values.v1.json`), format(document));
}
