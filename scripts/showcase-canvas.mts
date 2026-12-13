/** Explicit capture of a built entry screen. Pages only verifies and installs the saved files. */
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";
import { decodeOverview } from "../apps/canvas/src/data/overview.ts";
import { projects, verifyProject, type ShowcaseProject } from "./prepare-showcase.mts";

const widths = [390, 1440];
const hash = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
const read = (dir: string, file: string) => {
  const target = path.join(dir, file);
  assert(fs.lstatSync(target).isFile(), "Expected regular file: " + file);
  return fs.readFileSync(target);
};

export function checkCanvas(spec: ShowcaseProject, dir: string) {
  const bytes = read(dir, "graph.json");
  assert.equal(hash(bytes), spec.canvasSha256, spec.key + " changed graph");
  const graph = JSON.parse(bytes.toString());
  assert.equal(graph.capture.project, spec.project);
  assert.equal(graph.capture.commit, spec.commit);
  assert.match(graph.capture.buildSha256, /^[a-f0-9]{64}$/);
  assert.equal(hash(read(dir, "LICENSE")), spec.licenseSha256);
  assert.equal(graph.cells.length, widths.length);
  assert.equal(graph.overview.length, widths.length);
  const files = ["graph.json", "LICENSE"];
  for (const [i, width] of widths.entries()) {
    const cell = graph.cells[i];
    assert.equal(cell.width, width);
    assert.equal(cell.path, spec.route);
    assert.equal(cell.locale, "en-US");
    assert.equal(cell.status, "verified");
    assert(Array.isArray(cell.renderTree) && cell.renderTree.length >= 10, "Empty capture");
    assert.match(cell.image, new RegExp("^[a-f0-9]{64}-" + width + "[.]png$"));
    const png = read(dir, cell.image);
    assert.equal(hash(png), cell.imageSha256, "Changed canvas PNG");
    assert.equal(png.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
    assert.equal(png.readUInt32BE(16), width);
    assert.equal(cell.imageWidth, width);
    assert.equal(png.readUInt32BE(20), cell.imageHeight);
    assert(cell.imageHeight > 0 && png.length > 1000);
    assert.equal(graph.overview[i].width, width);
    assert.equal(graph.overview[i].path, spec.route);
    assert.equal(graph.overview[i].status, cell.status);
    assert.equal(graph.overview[i].image, cell.image);
    files.push(cell.image);
  }
  return { files, graph };
}

export function installCanvas(spec: ShowcaseProject, dir: string, destination: string) {
  const { files, graph } = checkCanvas(spec, dir);
  fs.mkdirSync(destination, { recursive: true });
  for (const file of files) fs.copyFileSync(path.join(dir, file), path.join(destination, file));
  fs.writeFileSync(path.join(destination, "overview.json"), JSON.stringify(decodeOverview(graph)));
}

function capture(spec: ShowcaseProject, checkout: string, out: string) {
  const build = verifyProject(spec, checkout);
  assert.equal(build.trackedChanges, 0, "Use an unmodified checkout");
  assert(spec.kind === "static" && spec.route === "/" && !spec.localStorage && !spec.archive);
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "dui-showcase-"));
  try {
    const root = path.join(home, "app");
    fs.cpSync(build.buildRoot, root, { recursive: true });
    fs.writeFileSync(
      path.join(root, "dui.json"),
      JSON.stringify({
        host: "static",
        path: spec.route,
        widths,
        maxRoutes: 1,
        locales: ["en-US"],
      }),
      { flag: "wx" },
    );
    const { output } = JSON.parse(
      execFileSync(process.env.DUI_BIN || "target/release/dui", ["map", root, "--capture"], {
        encoding: "utf8",
        maxBuffer: 32 * 1024 * 1024,
        timeout: 180_000,
        env: { ...process.env, HOME: home },
      }),
    );
    const { edges, nodes, overview } = JSON.parse(read(output, "graph.json").toString());
    const report = JSON.parse(read(output, "report.json").toString());
    assert.equal(report.cells.length, widths.length);
    const dir = path.join(home, "pack");
    fs.mkdirSync(dir);
    fs.copyFileSync(path.join(checkout, spec.licenseFile), path.join(dir, "LICENSE"));
    const cells = widths.map((width, index) => {
      const {
        path: route,
        scenario,
        state,
        planIndex,
        status,
        image,
        locale,
        observation,
      } = report.cells[index];
      assert.equal(report.cells[index].width, width);
      assert(!observation.redirectedTo, "Unexpected redirect");
      assert.match(image, /^[a-f0-9]{64}-[0-9]+[.]png$/);
      const png = read(output, image);
      fs.writeFileSync(path.join(dir, image), png);
      return {
        path: route,
        scenario,
        state,
        planIndex,
        status,
        image,
        locale,
        width,
        imageWidth: png.readUInt32BE(16),
        imageHeight: png.readUInt32BE(20),
        imageSha256: hash(png),
        renderTree: observation.renderTree,
      };
    });
    const capture = { project: spec.project, commit: spec.commit, buildSha256: build.buildDigest };
    const graph = Buffer.from(JSON.stringify({ capture, edges, nodes, overview, cells }) + "\n");
    fs.writeFileSync(path.join(dir, "graph.json"), graph);
    const canvasSha256 = hash(graph);
    checkCanvas({ ...spec, canvasSha256 }, dir);
    fs.cpSync(dir, path.join(out, spec.key), { recursive: true, force: false, errorOnExist: true });
    console.log(spec.key, "canvasSha256", canvasSha256);
  } finally {
    fs.rmSync(home, { recursive: true, force: true });
  }
}

if (import.meta.main) {
  const { values } = parseArgs({
    options: {
      capture: { type: "boolean" },
      projects: { type: "string" },
      out: { type: "string" },
      only: { type: "string" },
    },
  });
  assert(
    values.capture && values.projects && values.out && values.only,
    "Pass --capture --projects DIR --out NEW_DIR --only key1,key2",
  );
  for (const key of values.only.split(",")) {
    const spec = projects.find((p) => p.key === key);
    assert(spec, "Unknown project " + key);
    capture(spec, path.resolve(values.projects, key), path.resolve(values.out));
  }
}
