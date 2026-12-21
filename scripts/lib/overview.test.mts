// Shared archive decoders and the viewer design audit pack used by the scripts and the
// GPUI WebAssembly viewer checks.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { decodeOverview } from "./overview.ts";

test("decodeOverview reads one screen and rejects a graph that is not an archive", () => {
  const decoded = decodeOverview({
    nodes: [{ kind: "screen", id: "home", label: "/" }],
    edges: [{ kind: "redirectsTo", from: "/old", target: "home", evidence: "observed-all-states" }],
    overview: [{ path: "/", width: 390, status: "verified", image: "home.png" }],
  });
  assert.equal(decoded.screens.length, 1);
  assert.equal(decoded.screens[0]?.path, "/");
  assert.equal(decoded.screens[0]?.cells[0]?.image, "home.png");
  assert.deepEqual(decoded.screens[0]?.redirectedFrom, [
    { route: "/old", evidence: "observed-all-states" },
  ]);
  assert.equal(decoded.links.length, 0);
  assert.throws(() => decodeOverview(null), /Invalid archive graph/);
});

test("shared design audit resolves its own spec and plugin", () => {
  const designUrl = new URL("./audit/dui.json", import.meta.url);
  const design = JSON.parse(readFileSync(designUrl, "utf8")) as {
    designSpec: string;
    plugins: string[];
  };
  const resolved = [design.designSpec, ...design.plugins].map(
    (relative) => new URL(relative, designUrl),
  );
  assert.deepEqual(
    resolved.map((url) => url.href),
    ["rules.json", "viewer-check.mjs"].map(
      (name) => new URL(`./audit/${name}`, import.meta.url).href,
    ),
  );
  for (const url of resolved) assert.ok(existsSync(url), url.href);
  assert.doesNotThrow(() => JSON.parse(readFileSync(resolved[0]!, "utf8")));
});
