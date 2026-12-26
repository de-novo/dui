// Android-only entry point. The proof writer replaces this host alone in
// the caller's copy of the ledger after a complete, pinned replay.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, option, repoRoot } from "../chrome-models.mjs";
import { optionPath } from "../option-path.mts";
import { read } from "../metric-lengths/flutter.mts";
import { proofsPath } from "../platform-proofs.mjs";
import { direct } from "./direct.mts";
import { archive, findings, fingerprints, publish } from "./ledger.mts";
import { convert } from "./model.mts";
import { replay } from "./replay.mts";

export async function check() {
  for (const arg of process.argv.slice(2).filter((a) => a.startsWith("--"))) {
    assert.ok(
      ["--host", "--metric-lengths", "--host-data", "--out", "--tool", "--proofs"].includes(arg),
      "unexpected option " + arg,
    );
  }
  assert.equal(option("--host", "android-lengths"), "android-lengths");
  const source = optionPath("--host-data", join(archive, "source"));
  const manifest = read(join(repoRoot, "rules/controls/measured/android-lengths.v1.json"));
  assert.deepEqual(fingerprints(source), manifest.inputs, "Android host inputs changed");
  const base = optionPath("--out", "target/android-lengths");
  fs.mkdirSync(base, { recursive: true });
  const out = fs.mkdtempSync(join(base, "proof-"));
  console.log("Android control proof directory", out);
  const platform = process.env.DUI_ANDROID_HOST ?? join(repoRoot, "target/android-host");
  const fonts = join(out, "fonts");
  fs.mkdirSync(fonts);
  for (const file of ["DroidSansFallback.ttf", "RobotoMono.ttf"])
    fs.copyFileSync(join(adapterRoot, "fonts", file), join(fonts, file));
  fs.copyFileSync(join(platform, "fonts/Roboto-Regular.ttf"), join(fonts, "Roboto-Regular.ttf"));
  process.env.DUI_DRAW_FONTS = fonts;
  process.env.DUI_DRAW_BOXES = "1";
  process.env.DUI_DRAW_FONT_UNITS = "1";
  const rows = await direct(source, out);
  assert.deepEqual(rows, read(join(archive, "direct.json")), "direct comparison changed");
  const scores = await replay(source, out, rows);
  assert.deepEqual(scores, read(join(archive, "scores.json")), "equivalence results changed");
  const cells = findings(rows, scores, await convert(join(source, "res")));
  assert.deepEqual(cells, read(join(archive, "findings.json")));
  console.log(Object.keys(cells).length, "verified Android lengths");
  if (process.argv.includes("--proofs")) {
    const file = option("--proofs");
    publish(file && !file.startsWith("--") ? resolve(file) : proofsPath, cells);
  }
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) await check();
