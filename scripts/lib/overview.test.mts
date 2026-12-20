// The canvas viewer cannot import this directory: Vite serves only apps/canvas.
// These copies stay aligned with the viewer modules until that app is removed.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { decodeOverview } from "./overview.ts";

const canvas = new URL("../../apps/canvas/", import.meta.url);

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

test("shared decoders match the canvas modules", () => {
  for (const [shared, relative] of [
    ["overview.ts", "src/data/overview.ts"],
    ["comparison.ts", "src/data/comparison.ts"],
    ["sourcePreview.ts", "src/data/sourcePreview.ts"],
  ]) {
    assert.equal(
      readFileSync(new URL(shared, import.meta.url), "utf8"),
      readFileSync(new URL(relative, canvas), "utf8"),
      shared,
    );
  }
});

test("shared design audit resolves its spec and plugin beside the canvas pack", () => {
  const designUrl = new URL("./audit/dui.json", import.meta.url);
  const design = JSON.parse(readFileSync(designUrl, "utf8")) as {
    designSpec: string;
    plugins: string[];
  };
  assert.deepEqual(
    [design.designSpec, ...design.plugins].map((relative) =>
      readFileSync(new URL(relative, designUrl), "utf8"),
    ),
    ["rules.json", "viewer-check.mjs"].map((name) =>
      readFileSync(new URL(`audit/${name}`, canvas), "utf8"),
    ),
  );
  assert.equal(
    readFileSync(new URL("audit/dui.json", canvas), "utf8"),
    readFileSync(designUrl, "utf8"),
  );
});
