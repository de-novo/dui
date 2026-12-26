// Check CAReplicatorLayer with two independently tinted layers. Supplying
// the inherited color only once would make an incorrect reference.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { adapterRoot, option, repoRoot } from "./chrome-models.mjs";
import { read, sizes } from "./metric-lengths/flutter.mts";
import { requireHostGaps } from "./metric-lengths/ledger.mts";
import type { Node, Report } from "./metric-lengths/proof.mts";
import { optionPath } from "./option-path.mts";
import { readProofs, withoutCell, writeHostProofs } from "./platform-proofs.mjs";
import { readPng } from "./png.mjs";
import { copyTree, type Inputs } from "./replicator-model.mts";

const host = "appkit-replicators";
const cell = "style.repeatedCopyColor=inherit";
const key = host + " " + cell;
const entry = {
  host,
  source:
    "QuartzCore CAReplicatorLayer, .github/pr-evidence/appkit-ticks/reference.swift, offscreen macOS",
  options: [],
};
const finding = "shown in nested (light)";
const home = join(repoRoot, ".github/pr-evidence/appkit-ticks");
const sha = (data: Uint8Array) => createHash("sha256").update(data).digest("hex");
const scenes = ["nested", "removed", "alternate", "mixed"] as const;
type Scene = (typeof scenes)[number];
type Boxes = Record<string, number[]>;
type View = {
  width: number;
  height: number;
  scale: number;
  boxes: Boxes;
  rgba: Record<Scene, string>;
};
type Samples = { sha256: string; inputs: Record<Scene, Inputs>; views: View[] };
const viewName = ({ width, height, scale }: View) => width + "x" + height + "-" + scale;
const fixture = join(repoRoot, "rules/controls/measured", host + ".v1.json");

function trees(inputs: Samples["inputs"], width: number, height: number) {
  const build = (scene: Scene) => copyTree(inputs[scene], width, height);
  const nested = build("nested"),
    removed = build("removed"),
    alternate = build("alternate"),
    mixed = build("mixed");
  const color = "style.repeatedCopyColor=color";
  const stripChild = (node: Node) => ({
    ...node,
    children: [withoutCell(node.children[0], color)],
  });
  assert.deepEqual(stripChild(nested), removed);
  assert.deepEqual(stripChild(alternate), removed);
  assert.deepEqual(mixed.children, nested.children);
  assert.deepEqual(withoutCell({ ...nested, children: [] }, color), { ...mixed, children: [] });
  const tint = (node: Node) =>
    node.style.filter((d) => d.property === "repeatedCopyColor").map((d) => d.value);
  const expected = [{ kind: "color", value: "#40c080ff" }];
  assert.deepEqual(tint(nested), expected);
  assert.deepEqual(tint(nested.children[0]), expected);
  assert.deepEqual(tint(alternate.children[0]), [{ kind: "color", value: "#ff00ffff" }]);
  const inherit = structuredClone(nested);
  const declaration = inherit.children[0].style.find((d) => d.property === "repeatedCopyColor");
  assert.ok(declaration);
  declaration.value = { kind: "keyword", value: "inherit" };
  assert.deepEqual(withoutCell(inherit, cell), removed);
  return { nested, removed, alternate, mixed, inherit };
}

export function samples(): Samples {
  return read(fixture);
}
export function validate(archive: Samples) {
  assert.equal(archive.sha256, sha(fs.readFileSync(join(home, "reference.swift"))));
  const required = new Set(sizes.flatMap(([w, h]) => [1, 2].map((s) => w + "x" + h + "-" + s)));
  for (const view of archive.views) {
    const name = viewName(view);
    assert.ok(required.delete(name), "unexpected or duplicate view " + name);
    assert.deepEqual(view.boxes.case, [0, 0, view.width, view.height]);
    for (const scene of scenes) {
      const png = readPng(join(home, name + "-sdk-" + scene + ".png"));
      assert.deepEqual(
        [png.width, png.height, png.channels],
        [view.width * view.scale, view.height * view.scale, 4],
      );
      assert.equal(sha(png.pixels), view.rgba[scene], "wrong SDK view or control");
    }
  }
  assert.equal(required.size, 0, "missing SDK view");
}

function compare(view: View, dir: string, scene: Scene | "inherit") {
  const file = join(dir, scene + ".png");
  const report: Report = read(file + ".json");
  assert.equal(report.error, undefined);
  assert.deepEqual([report.open, report.unresolved, report.unrenderable], [[], [], []]);
  assert.equal(report.boxes.length, Object.keys(view.boxes).length);
  assert.deepEqual(
    Object.fromEntries(report.boxes.map((b) => [b.id, [b.x, b.y, b.width, b.height]])),
    view.boxes,
  );
  const png = readPng(file);
  assert.deepEqual(
    [png.width, png.height, png.channels],
    [view.width * view.scale, view.height * view.scale, 4],
  );
  assert.equal(
    sha(png.pixels),
    view.rgba[scene === "inherit" ? "nested" : scene],
    scene + " differs from QuartzCore",
  );
  return png.pixels;
}

export function changed(
  original: Buffer,
  control: Buffer,
  input: Inputs,
  view: Pick<View, "width" | "scale">,
) {
  const { width, scale } = view;
  const [left, top] = input.frame;
  const [dx, dy] = input.step;
  // Movement, or a change elsewhere on the page, cannot substitute for a
  // visible color change inside every tile of every copy.
  let inside = 0;
  for (let i = 0; i < input.count; i++)
    for (const {
      frame: [x, y, w, h],
    } of input.tiles) {
      for (let row = 0; row < h * scale; row++) {
        const start = (((top + y + dy * i) * scale + row) * width + left + x + dx * i) * scale * 4;
        for (let p = start; p < start + w * scale * 4; p += 4) {
          if (original.readUInt32LE(p) === control.readUInt32LE(p)) throw Error("unchanged tile");
          inside++;
        }
      }
    }
  let total = 0;
  for (let p = 0; p < original.length; p += 4)
    if (original.readUInt32LE(p) !== control.readUInt32LE(p)) total++;
  assert.ok(inside > 8 && inside === total, "change outside copied content");
}

function replay(archive: Samples, view: View, out: string, tool: string) {
  const { width, height, scale } = view;
  const dir = fs.mkdtempSync(join(out, viewName(view) + "-"));
  const roots = trees(archive.inputs, width, height);
  const rows = Object.entries(roots).map(([name, root]) => {
    const file = join(dir, name + ".json");
    const value = archive.inputs.nested.rootSize;
    fs.writeFileSync(
      file,
      JSON.stringify({
        schemaVersion: 1,
        extractor: { name: host, version: "1" },
        files: [{ path: "host", language: "swift", sha256: archive.sha256 }],
        components: [{ id: "host#controls", name: "controls", location: root.location, root }],
        documentStyle: { rootFontSize: { value, unit: "px" }, colorScheme: "light" },
      }),
    );
    return [file, join(dir, name + ".png"), width, height, scale, 1].join("\t");
  });
  const list = join(dir, "draw.tsv");
  fs.writeFileSync(list, rows.join("\n") + "\n");
  execFileSync(tool, [list], {
    stdio: "inherit",
    env: { ...process.env, DUI_DRAW_FONTS: join(adapterRoot, "fonts"), DUI_DRAW_BOXES: "1" },
  });
  const inherited = compare(view, dir, "inherit");
  for (const scene of scenes) {
    const other = compare(view, dir, scene);
    if (scene === "nested") assert.ok(inherited.equals(other));
    else changed(inherited, other, archive.inputs.nested, view);
  }
}

export function runReplicators() {
  assert.ok(!process.argv.includes("--host-data") && !process.argv.includes("--seed"));
  assert.equal(option("--filter", "nested"), "nested");
  assert.ok(
    !process.argv.includes("--proofs") || !process.argv.includes("--filter"),
    "only the complete replay may write proofs",
  );
  requireHostGaps([cell]);
  const archive = samples();
  validate(archive);
  const tool = optionPath("--tool", join(adapterRoot, "target/debug/draw-models"));
  const out = optionPath("--out", join(adapterRoot, "target", host));
  fs.mkdirSync(out, { recursive: true });
  const series: Record<string, string> = {};
  for (const view of archive.views) {
    replay(archive, view, out, tool);
    series[view.width + "x" + view.height + "@" + view.scale + "x"] = "equal";
  }
  const file = process.argv.includes("--proofs") ? optionPath("--proofs", "") : undefined;
  if (file) {
    writeHostProofs(host, entry, { [cell]: finding }, file);
    const ledger = readProofs(file);
    ledger.series = Object.fromEntries(
      Object.entries({ ...ledger.series, [key]: series }).sort(([a], [b]) =>
        a < b ? -1 : a > b ? 1 : 0,
      ),
    );
    fs.writeFileSync(file, JSON.stringify(ledger, null, 2) + "\n");
  }
  const ledger = readProofs(file);
  assert.deepEqual(ledger.hosts[host], entry);
  assert.equal(ledger.cells[key], finding);
  assert.deepEqual(ledger.series?.[key], series);
  console.log("Nested replicators: 4 complete SDK comparisons, 20 exact draws");
}
