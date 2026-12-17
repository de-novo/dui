import assert from "node:assert/strict";
import test from "node:test";
import { mkdtempSync, rmSync, symlinkSync, writeFileSync, renameSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { sessionBytes, motionFps } from "./viewer-session.mts";
import { measureLoad, verifyLoad, mapPeakBytes, snapshotInputs } from "./viewer-load.mts";

function fixture() {
  const id = "view-0.html#document";
  const children = ["0", "1"].map((value) => ({
    kind: "element",
    id: "row-" + value,
    tag: "li",
    props: { "data-key": { kind: "literal", value } },
  }));
  return {
    screens: [{ route: "/view-0.html", component: id, name: "Records 0 run 17" }],
    components: [{ id, root: { kind: "element", id: "root", tag: "html", children } }],
  };
}

test("an intact load fixture requires a fresh title and its actual document", () => {
  verifyLoad(fixture(), 1, 2, 17);
  assert.throws(() => verifyLoad(fixture(), 1, 2, 18));
  assert.throws(() => verifyLoad(fixture(), 2, 2, 17));
  const stale = fixture();
  stale.screens[0].component = "view-1.html#document";
  assert.throws(() => verifyLoad(stale, 1, 2, 17));
  const duplicate = fixture();
  duplicate.components.push(duplicate.components[0]);
  assert.throws(() => verifyLoad(duplicate, 1, 2, 17));
});

test("total counts cannot hide a missing, duplicated or reordered item", () => {
  assert.throws(() => verifyLoad(fixture(), 1, 3, 17));
  const model = fixture();
  const children = model.components[0].root.children;
  children.reverse();
  assert.throws(() => verifyLoad(model, 1, 2, 17));
  children.reverse();
  children[1].id = children[0].id;
  assert.throws(() => verifyLoad(model, 1, 2, 17));
});

test("the load runner checks binary identity and repeat bounds before launching", async () => {
  await assert.rejects(measureLoad(import.meta.filename, "0".repeat(64), 1), /CLI differs/);
  for (const n of [0, 1.5, 1001])
    await assert.rejects(measureLoad(import.meta.filename, "", n), assert.AssertionError);
});

test("map peak RSS has platform-specific units and exactly one positive reading", () => {
  const stats =
    " 0.15 real  0.11 user  0.01 sys\n  4096  maximum resident set size\n  0 page faults\n";
  assert.equal(mapPeakBytes("darwin", stats), 4096);
  assert.equal(mapPeakBytes("linux", "4096\n"), 4194304);
  for (const text of ["", "0", "-1", "1.25", "123 kB", "9999999999999999", "1\n2", stats])
    assert.throws(() => mapPeakBytes("linux", text));
  for (const text of [
    stats + stats,
    "  4096",
    "x 9 maximum resident set size",
    "0 maximum resident set size",
  ])
    assert.throws(() => mapPeakBytes("darwin", text));
  assert.throws(() => mapPeakBytes("other", "100"));
});
test("input snapshots detect changed contents and replacements without following links", () => {
  const root = mkdtempSync(join(tmpdir(), "dui-input-test-"));
  try {
    const file = join(root, "index.html");
    writeFileSync(file, "alpha");
    const editable = snapshotInputs(root, file);
    const before = snapshotInputs(root);
    assert.equal(snapshotInputs(root), before);
    writeFileSync(file, "bravo");
    const changed = snapshotInputs(root);
    assert.notEqual(changed, before);
    assert.equal(snapshotInputs(root, file), editable);
    writeFileSync(join(root, "next"), "bravo");
    renameSync(join(root, "next"), file);
    assert.notEqual(snapshotInputs(root), changed);
    assert.notEqual(snapshotInputs(root, file), editable);
    if (process.platform !== "win32") {
      symlinkSync(file, join(root, "other"));
      assert.throws(() => snapshotInputs(root), /file type/);
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("viewer RSS follows the two process trees, including nested and out-of-order children", () => {
  const sample = "  10  1  100\n 23  22  40\n 12  10  60\n 22  20  30\n 20  1  200\n 9  1  999";
  assert.equal(sessionBytes(sample, 10, 20), 430 * 1024);
  for (const broken of [
    "",
    sample + "\njunk",
    sample + "\n20 1 200",
    sample.replace("20  1  200", "20 1 0"),
    sample.replace("22  20", "22  9"),
    sample.replace("10  1", "11 1"),
  ])
    assert.throws(() => sessionBytes(broken, 10, 20));
});

test("camera FPS counts changed transforms over all elapsed time and rejects idle or incomplete traces", () => {
  const pan = [
    { ms: 0, x: 1, zoom: 1 },
    { ms: 20, x: 2, zoom: 1 },
    { ms: 2000, x: 2, zoom: 1 },
  ];
  assert.equal(motionFps(pan, "pan"), 0.5);
  assert.throws(() => motionFps(pan, "zoom"));
  const zoom = pan.map((p) => ({ ...p, zoom: p.x }));
  assert.equal(motionFps(zoom, "zoom"), 0.5);
  assert.throws(() => motionFps(zoom, "pan"));
  for (const bad of [
    [],
    pan.slice(0, 2),
    pan.slice(1),
    [...pan, pan[2]],
    [pan[0], { ...pan[2], x: NaN }],
    [pan[0], { ...pan[2], ms: Infinity }],
  ])
    assert.throws(() => motionFps(bad, "pan"));
});
