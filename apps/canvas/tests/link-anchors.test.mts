import assert from "node:assert/strict";
import test from "node:test";
import type { Cell, RenderNode, Screen, ScreenLink } from "../src/data/overview.ts";
import {
  anchorsTo,
  deckLinks,
  measureModelAnchorCandidates,
  navigationSources,
  hrefLeadsTo,
  linkPath,
  modelAnchorsTo,
  modelEdgeNodeIdsByPair,
  screenPairKey,
  treeCell,
} from "../src/model/linkAnchors.ts";

const node = (id: string, tag: string, rect: RenderNode["rect"], href?: string): RenderNode => ({
  id,
  tag,
  text: id,
  rect,
  style: {},
  ...(href ? { attributes: { href } } : {}),
});

const cell = (renderTree: RenderNode[], extra: Partial<Cell> = {}): Cell => ({
  path: "/docs/",
  width: 1000,
  status: "verified",
  image: "a.png",
  imageWidth: 2000,
  imageHeight: 4000,
  renderTree,
  ...extra,
});

test("linkPath drops hashes and index.html and keeps queries", () => {
  assert.equal(linkPath("/"), "/");
  assert.equal(linkPath("/index.html"), "/");
  assert.equal(linkPath("/docs/index.html#top"), "/docs/");
  assert.equal(linkPath("/cli.html?tab=mcp#x"), "/cli.html?tab=mcp");
});

test("anchorsTo resolves relative hrefs in document order as capture fractions", () => {
  // A 2x PNG: 2000 × 4000 image pixels are 1000 × 2000 CSS pixels.
  const tree = [
    node("nav", "a", { x: 500, y: 10, width: 100, height: 20 }, "../cli.html"),
    node("brand", "a", { x: 0, y: 10, width: 80, height: 20 }, "./"),
    node("btn", "button", { x: 0, y: 0, width: 10, height: 10 }),
    node("cta", "a", { x: 200, y: 400, width: 200, height: 40 }, "/cli.html#flags"),
    node("hidden", "a", { x: 0, y: 0, width: 0, height: 0 }, "/cli.html"),
    node("external", "a", { x: 0, y: 50, width: 50, height: 10 }, "https://x.test/cli.html"),
    node("below", "a", { x: 0, y: 2500, width: 50, height: 10 }, "/cli.html"),
  ];
  assert.deepEqual(anchorsTo(cell(tree), "/docs/", "/cli.html"), [
    { x: 0.5, y: 0.005, width: 0.1, height: 0.01 },
    { x: 0.2, y: 0.2, width: 0.2, height: 0.02 },
  ]);
  assert.deepEqual(anchorsTo(cell(tree), "/docs/", "/docs/index.html"), [
    { x: 0, y: 0.005, width: 0.08, height: 0.01 },
  ]);
  assert.deepEqual(anchorsTo(cell(tree), "/docs/", "/missing"), []);
  assert.deepEqual(anchorsTo(cell([]), "/docs/", "/cli.html"), []);
  assert.deepEqual(anchorsTo(cell(tree, { imageHeight: undefined }), "/docs/", "/cli.html"), []);
});

test("anchorsTo clips anchors that leave the capture on the left or right", () => {
  const tree = [node("wide", "a", { x: -100, y: 0, width: 1200, height: 10 }, "/a")];
  assert.deepEqual(anchorsTo(cell(tree), "/", "/a"), [{ x: 0, y: 0, width: 1, height: 0.005 }]);
});

test("treeCell finds the capture behind an overview entry", () => {
  const tree = [node("a", "a", { x: 0, y: 0, width: 10, height: 10 }, "/")];
  const full = cell(tree, { image: "x.png" });
  const stated = cell(tree, { image: "y.png", state: "open", width: 375 });
  const narrow = cell(tree, { image: "z.png", width: 375 });
  const screen: Screen = { id: "s", path: "/docs/", cells: [stated, full, narrow] };
  const entry = cell([], { image: "x.png", renderTree: undefined });
  assert.equal(treeCell(screen, entry), full);
  assert.equal(treeCell(screen, full), full);
  assert.equal(
    treeCell(screen, cell([], { image: "gone.png", width: 375, renderTree: undefined })),
    narrow,
  );
  assert.equal(treeCell(screen, undefined), undefined);
});

const screenLink = (source: string, target: string, modelEdge?: string): ScreenLink => ({
  source,
  target,
  ...(modelEdge ? { modelEdge } : {}),
  provenance: "extracted",
  replayVerified: false,
});

test("modelEdgeNodeIdsByPair accepts only model edges resolved to the link target", () => {
  const model = {
    edges: [
      {
        id: "edge-a",
        from: "node-a",
        kind: "link",
        to: { kind: "screen", screen: "route:/target" },
      },
      {
        id: "edge-b",
        from: "node-b",
        kind: "link",
        to: { kind: "screen", screen: "route:/target" },
      },
      {
        id: "edge-other",
        from: "node-other",
        kind: "link",
        to: { kind: "screen", screen: "route:/other" },
      },
      { id: "edge-opaque", from: "node-opaque", kind: "link", to: { kind: "opaque" } },
    ],
  };
  const ids = modelEdgeNodeIdsByPair(model, [
    screenLink("route:/", "route:/target", "edge-a"),
    screenLink("route:/", "route:/target", "edge-b"),
    screenLink("route:/", "route:/target", "edge-other"),
    screenLink("route:/", "route:/target", "edge-opaque"),
    screenLink("route:/", "route:/target"),
  ]);
  assert.deepEqual(
    ids.get(screenPairKey("route:/", "route:/target")),
    new Set(["node-a", "node-b"]),
  );
  assert.equal(ids.size, 1);
});

test("modelAnchorsTo keeps document order and combines model proof with href resolution", () => {
  const box = (x: number) => ({ x, y: 0.1, width: 0.2, height: 0.05 });
  const candidates = [
    { href: "../missing", box: box(0) },
    { nodeId: "node-b", box: box(0.1) },
    { href: "../target#section", box: box(0.2) },
    { nodeId: "node-unproven", href: "../target", box: box(0.3) },
    { href: "https://external.test/target", box: box(0.4) },
  ];
  assert.deepEqual(modelAnchorsTo(candidates, "/docs/", "/target", new Set(["node-b"])), [
    box(0.1),
    box(0.2),
    box(0.3),
  ]);
  assert.deepEqual(modelAnchorsTo(candidates, "/docs/", "/target", new Set()), [
    box(0.2),
    box(0.3),
  ]);
});

test("hrefLeadsTo resolves model hrefs like capture hrefs", () => {
  assert.equal(hrefLeadsTo("?view=model", "/", "/?view=model"), true);
  assert.equal(hrefLeadsTo("?", "/?view=model", "/"), true);
  assert.equal(hrefLeadsTo("./index.html#top", "/docs/", "/docs/"), true);
  assert.equal(hrefLeadsTo("../target", "/docs/", "/target"), true);
  assert.equal(hrefLeadsTo("http://dui.invalid/target", "/docs/", "/target"), true);
  assert.equal(hrefLeadsTo("https://example.test/target", "/docs/", "/target"), false);
  assert.equal(hrefLeadsTo("mailto:hello@example.test", "/docs/", "/target"), false);
});

test("measure only outgoing sources, preserving href-only links and per-card node IDs", () => {
  const links = [
    { source: "a", target: "b" },
    { source: "a", target: "c" },
    { source: "b", target: "a" },
    { source: "c", target: "d" },
    { source: "d", target: "a", origin: "overlay" },
  ];
  const ids = navigationSources(
    links,
    new Map([
      [screenPairKey("a", "b"), new Set(["one"])],
      [screenPairKey("a", "c"), new Set(["two"])],
      [screenPairKey("b", "a"), new Set(["other"])],
    ]),
  );
  assert.deepEqual(ids.get("a"), new Set(["one", "two"]));
  assert.deepEqual(ids.get("b"), new Set(["other"]));
  assert.deepEqual(ids.get("c"), new Set());
  assert.equal(ids.has("d"), false);
  let reads = 0;
  const frame = {
    getBoundingClientRect() {
      reads++;
    },
  } as unknown as Element;
  const root = { querySelectorAll: () => [] } as unknown as ParentNode;
  assert.deepEqual(measureModelAnchorCandidates(root, frame, new Set()), []);
  assert.equal(reads, 0);
});

test("phone destinations keep the first four unique, present, non-self links", () => {
  const screens = ["a", "b", "c", "d", "e", "f"].map((id) => ({ id, path: "/" + id, cells: [] }));
  const links = ["a", "b", "absent", "c", "b", "f", "d", "e"].map((target) => ({
    source: "a",
    target,
  }));
  assert.deepEqual(
    deckLinks(screens, links)
      .get("a")
      ?.map((s) => s.id),
    ["b", "c", "f", "d"],
  );
});
