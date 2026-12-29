// Run the stock comparator with a private measured catalog. The SDK captures
// are tight frames. Only the GPUI viewport changes between the two passes.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve, dirname } from "node:path";
import { execFileSync } from "node:child_process";
import { measure } from "../../../scripts/platforms/android-look/pictures.mjs";
import { PROBES } from "../../../scripts/platforms/android-look/probes.mjs";
const read = (file) => JSON.parse(fs.readFileSync(file));
const native = join(import.meta.dirname, "native");
const raw = read(join(native, "facts-0.json"));
const catalog = read("rules/controls/measured/compose-styles.v1.json");
assert.deepEqual(raw.system, catalog.system);
assert.deepEqual(raw.theme, catalog.theme);
for (const [id, one] of Object.entries(raw.cases)) {
  for (const [scheme, scene] of Object.entries(one.scenes)) {
    one.scenes[scheme] = {
      colors: scene.colors,
      measured: measure(join(native, "pictures", id + "-" + scheme), one, PROBES),
    };
  }
}
for (const id of ["style.bullets_default", "style.text_background_border"])
  assert.deepEqual(raw.cases[id], catalog.cases[id]);
const out = resolve(process.argv[2]),
  workspace = join(out, "comparison");
const scripts = "adapters/render-gpui/scripts";
fs.mkdirSync(workspace, { recursive: true });
fs.cpSync(scripts, join(workspace, scripts), { recursive: true });
function link(src, dest = src) {
  const file = join(workspace, dest);
  fs.mkdirSync(dirname(file), { recursive: true });
  fs.symlinkSync(resolve(src), file);
}
for (const file of [
  "rules/render",
  "adapters/native-map",
  "scripts",
  "target/debug/examples",
  "adapters/render-gpui/fixtures",
])
  link(file);
for (const f of fs.readdirSync("rules/controls")) if (f !== "measured") link("rules/controls/" + f);
const facts = "rules/controls/measured";
for (const f of fs.readdirSync(facts)) if (f !== "compose-styles.v1.json") link(join(facts, f));
const drawn = "target/android-host/compose/drawn";
link(join(native, "pictures"), drawn + "/pictures");
link(process.env.DUI_DRAW_FONTS, drawn + "/fonts");
for (const [width, height] of [
  [390, 844],
  [1440, 920],
]) {
  const measured = {
    ...catalog,
    cases: raw.cases,
    system: { ...catalog.system, screen: { width, height } },
  };
  fs.writeFileSync(join(workspace, facts, "compose-styles.v1.json"), JSON.stringify(measured));
  for (const scale of [1, 2]) {
    const dir = join(out, width + "-" + scale);
    execFileSync(
      process.execPath,
      [
        join(workspace, scripts, "compare-platform-pictures.mjs"),
        "--host",
        "compose-styles",
        "--scale",
        String(scale),
        "--tool",
        resolve(process.argv[4]),
        "--out",
        dir,
        "--json",
        dir + ".json",
      ],
      { stdio: "inherit" },
    );
    const rows = read(dir + ".json");
    assert.equal(rows.length, Object.keys(raw.cases).length);
    for (const row of rows) assert.equal(row.scene, "light");
    console.log(width, scale, rows.map((r) => (r.verdict === "equal" ? "." : r.pixels)).join(" "));
  }
}
