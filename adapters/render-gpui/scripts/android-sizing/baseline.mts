// Before density-aware sizing moved to Rust, the XML adapter omitted the
// fitting declarations without a density. The current adapter reports a gap
// in that case. Keep the actual old inputs separate from the converter under test.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { join, sep } from "node:path";
import { gunzipSync } from "node:zlib";
import type { Inputs } from "../android-lengths/model.mts";

const archive = new URL("../../fixtures/android-sizing/before.json.gz", import.meta.url);

// Recorded by inputs(dir) at a97f3e627aa90d6e24ef82b386917558375949c9.
// Check the XML dependencies too. A layout can reference a changed array or drawable.
export function baseline(res: string): Inputs {
  const digest = createHash("sha256");
  const files = readdirSync(res, { recursive: true, encoding: "utf8" })
    .filter((file) => file.endsWith(".xml"))
    .map((file) => file.split(sep).join("/"));
  for (const file of files.sort()) {
    digest
      .update(file)
      .update("\0")
      .update(readFileSync(join(res, file)))
      .update("\0");
  }
  assert.equal(
    digest.digest("hex"),
    "e6149a70b02a0ee3c25a2ea04bdf0dab10670caff14a2b4e7e090935aef549ed",
    "Android sizing resources differ from the recorded inputs",
  );
  const json = gunzipSync(readFileSync(archive), { maxOutputLength: 512 * 1024 });
  assert.equal(
    createHash("sha256").update(json).digest("hex"),
    "36f111c38baf18bb5c48570f2848188eec5277ed9ec0dbc56d8d139cd4a29d02",
  );
  const before: Inputs = new Map(JSON.parse(json.toString("utf8")));
  const layouts = files.filter((file) => file.startsWith("layout/"));
  assert.equal(before.size, layouts.length);
  for (const [name, { xml, node }] of before) {
    assert.equal(node.id, "layout.0");
    assert.equal(xml, readFileSync(join(res, "layout", name + ".xml"), "utf8"));
  }
  return before;
}
