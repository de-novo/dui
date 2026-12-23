// Keeps the measured part of rules/controls/cupertino.v1.json, the look of Flutter's Cupertino
// widgets, in step with what the Flutter reference host recorded in
// rules/controls/measured/flutter.v1.json. The host reads every CupertinoColors constant in
// light and dark, and samples the inks of CupertinoCheckbox and CupertinoRadio. This script
// owns the table's `system`, its `measured` source, each system color token, and the tokens
// the checkbox and radio inks give. The sizes, parts and states stay written by hand from the
// widget sources the table cites; the comparison with the host checks them.
//
// It edits only the lines it owns, so the hand-written table keeps its compact layout.
//
//   node scripts/platforms/cupertino-look.mjs            compare with the recorded table
//   node scripts/platforms/cupertino-look.mjs --write    write the table
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const path = (relative) => fileURLToPath(new URL(`../../${relative}`, import.meta.url));
const MEASURED = path("rules/controls/measured/flutter.v1.json");
const OUTPUT = path("rules/controls/cupertino.v1.json");

const MEASURED_SOURCE =
  "rules/controls/measured/flutter.v1.json (scripts/platforms/flutter-host, flutter test): CupertinoColors, the inks of CupertinoCheckbox and CupertinoRadio, and the places of the wheels";

/// The tokens the checkbox and radio inks give: the case and scheme, the ink, and the layer.
const INKS = {
  checkFill: { dark: ["checkbox-cupertino-checked", "box", "fill"] },
  checkMark: {
    light: ["checkbox-cupertino-checked", "box", "mark"],
    dark: ["checkbox-cupertino-checked", "box", "mark"],
  },
};

/// The system version the host measured, from its own description.
function system(measured) {
  const version = /Flutter (\d+\.\d+\.\d+)/.exec(measured.source);
  if (!version) throw new Error(`no Flutter version in: ${measured.source}`);
  return `Flutter ${version[1]}`;
}

function ink(measured, scheme, [name, part, layer]) {
  const value = measured.cases[name]?.scenes?.[scheme]?.measured?.inks?.[part]?.[layer];
  if (!value) throw new Error(`${name} ${scheme}: no ${part} ${layer} ink measured`);
  return value;
}

/// The color tokens as the measured file gives them, by token. A token whose source is
/// `colors` and that names a CupertinoColors constant takes both of its values from the host.
function measuredColors(table, measured) {
  const colors = {};
  for (const [token, entry] of Object.entries(table.colors)) {
    const constant = measured.colors[token];
    if (entry.source === "colors" && constant) {
      colors[token] = { ...entry, light: constant.light, dark: constant.dark };
    } else if (INKS[token]) {
      const next = { ...entry, source: "measured" };
      for (const [scheme, where] of Object.entries(INKS[token])) next[scheme] = ink(measured, scheme, where);
      colors[token] = next;
    }
  }
  return colors;
}

/// One color entry in the table's compact layout: `{"light": "#…", "dark": "#…", …}`.
function compact(entry) {
  const order = ["light", "dark", "source", "author"];
  const keys = [...order.filter((key) => key in entry), ...Object.keys(entry).filter((key) => !order.includes(key))];
  return `{${keys.map((key) => `${JSON.stringify(key)}: ${JSON.stringify(entry[key])}`).join(", ")}}`;
}

function replaceLine(lines, pattern, text, what) {
  const found = lines.flatMap((line, index) => (pattern.test(line) ? [index] : []));
  if (found.length !== 1) throw new Error(`${what}: ${found.length} lines match`);
  lines[found[0]] = text(lines[found[0]]);
}

export function rewrite(text, measured) {
  const table = JSON.parse(text);
  const lines = text.split("\n");
  const look = '  "look": "cupertino",';
  const systemLine = `  "system": ${JSON.stringify(system(measured))},`;
  const at = lines.indexOf(look);
  if (at < 0) throw new Error("no look line");
  if (lines[at + 1].startsWith('  "system": ')) lines[at + 1] = systemLine;
  else lines.splice(at + 1, 0, systemLine);

  const sourceLine = `    "measured": ${JSON.stringify(MEASURED_SOURCE)},`;
  const sources = lines.indexOf('  "sources": {');
  if (sources < 0) throw new Error("no sources block");
  if (lines[sources + 1].startsWith('    "measured": ')) lines[sources + 1] = sourceLine;
  else lines.splice(sources + 1, 0, sourceLine);

  const start = lines.indexOf('  "colors": {');
  const end = lines.indexOf("  },", start);
  if (start < 0 || end < 0) throw new Error("no colors block");
  const block = lines.slice(start + 1, end);
  for (const [token, entry] of Object.entries(measuredColors(table, measured))) {
    const pattern = new RegExp(`^    ${JSON.stringify(token)}: \\{.*\\},?$`);
    replaceLine(block, pattern, (line) => `    ${JSON.stringify(token)}: ${compact(entry)}${line.endsWith(",") ? "," : ""}`, token);
  }
  lines.splice(start + 1, block.length, ...block);
  const next = lines.join("\n");
  JSON.parse(next);
  return next;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const current = readFileSync(OUTPUT, "utf8");
  const text = rewrite(current, JSON.parse(readFileSync(MEASURED, "utf8")));
  if (process.argv.includes("--write")) {
    writeFileSync(OUTPUT, text);
    console.log("wrote rules/controls/cupertino.v1.json");
  } else {
    const same = current === text;
    console.log(same ? "cupertino look: same as generated" : "cupertino look: differs from the measured file");
    process.exitCode = same ? 0 : 1;
  }
}
