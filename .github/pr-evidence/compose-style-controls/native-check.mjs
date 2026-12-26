// Verify the capture set without writing into the shared measured catalog.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
const here = import.meta.dirname;
const sha = (file) => createHash("sha256").update(fs.readFileSync(file)).digest("hex");
const manifest = JSON.parse(fs.readFileSync(join(here, "sha256.json")));
const dir = process.argv[2] ?? join(here, "native");
for (const [path, expected] of Object.entries(manifest.files))
  assert.equal(sha(join(dir, path)), expected, path);
if (!process.argv[2])
  assert.deepEqual(
    fs.readdirSync(join(dir, "pictures")).sort(),
    Object.keys(manifest.files)
      .filter((f) => f.startsWith("pictures/"))
      .map((f) => f.slice(9))
      .sort(),
  );
else
  for (const [path, expected] of Object.entries(manifest.originals))
    assert.equal(sha(join(dir, "pictures", path)), expected, path);
for (const [file, expected] of Object.entries(manifest.fonts)) {
  const where =
    file === "DroidSansFallback.ttf" ? "adapters/render-gpui/fonts" : process.env.DUI_DRAW_FONTS;
  assert.equal(sha(join(where, file)), expected, file);
}
console.log("Verified SDK facts, captures and font inputs");
