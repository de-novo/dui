#!/usr/bin/env node
// Compare render-web geometry with a Chrome oracle dump for one expanded component.
// Usage:
//   node scripts/compare-geometry.mts --model expanded.json --component COMPONENT \
//     --chrome chrome.json [--out report.json] [--boxes-out boxes.json] \
//     [--width PX] [--height PX] [--alignment identity|order] [--boxes boxes.json]
// The script builds adapters/render-web when needed, renders the expanded model in
// Chrome as an explicit verification step, exports every [data-dui-node] box, pairs
// model and oracle elements with the shared identity aligner, and reports per-axis
// shares within 2px and 4px plus the worst offenders. `--alignment order` keeps the
// old document-order pairing for comparison.
import {
  copyFileSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import {
  alignElements,
  bodySubtreeElements,
  chromeAlignmentElements,
  collectModelElements,
  modelAlignmentElements,
  type Json,
} from "./oracle-alignment.mts";

type Args = Record<string, string> & { alignment?: "identity" | "order" };

function args(argv: string[]): Args {
  const out: Args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (!arg.startsWith("--")) continue;
    out[arg.slice(2)] = argv[++i];
  }
  return out;
}

function readJson(path: string): Json {
  return JSON.parse(readFileSync(path, "utf8"));
}

function run(command: string, args: string[], cwd: string, env: NodeJS.ProcessEnv): void {
  const result = spawnSync(command, args, { cwd, env, encoding: "utf8" });
  if (result.status !== 0) {
    throw new Error(
      `${command} ${args.join(" ")} failed (${result.status})\n${result.stdout}\n${result.stderr}`,
    );
  }
}

function numeric(value: unknown): number {
  return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

function main(): void {
  const options = args(process.argv.slice(2));
  if (!options.model || !options.component || !options.chrome) {
    console.error(
      "usage: node scripts/compare-geometry.mts --model expanded.json --component COMPONENT --chrome chrome.json [--out report.json] [--boxes-out boxes.json] [--boxes boxes.json] [--width PX] [--height PX] [--alignment identity|order]",
    );
    process.exit(2);
  }
  const repoRoot = resolve(import.meta.dirname, "..");
  const adapterRoot = resolve(repoRoot, "adapters/render-web");
  const renderer = resolve(adapterRoot, "dist/render-model.js");
  const env = {
    ...process.env,
    DUI_CHROME: process.env.DUI_CHROME ?? process.env.DUI_CHROMIUM ?? process.env.CHROME_PATH,
  };
  const precomputedBoxes = options.boxes ? resolve(options.boxes) : undefined;
  if (!precomputedBoxes && !existsSync(renderer)) run("npm", ["run", "build"], adapterRoot, env);

  const model = readJson(options.model);
  const chrome = readJson(options.chrome);
  const component = (model.components ?? []).find((item: Json) => item.id === options.component);
  if (!component) throw new Error(`component not found: ${options.component}`);
  const width = Number(options.width ?? chrome.viewport?.width ?? 390);
  const height = Number(options.height ?? chrome.viewport?.height ?? 844);

  const temp = mkdtempSync(join(tmpdir(), "dui-geometry-"));
  try {
    const renderedPng = join(temp, "render.png");
    const tempBoxes = join(temp, "boxes.json");
    if (!precomputedBoxes) {
      run(
        process.execPath,
        [
          renderer,
          "--model",
          resolve(options.model),
          "--component",
          options.component,
          "--width",
          String(width),
          "--height",
          String(height),
          "--out",
          renderedPng,
          "--boxes-out",
          tempBoxes,
        ],
        repoRoot,
        env,
      );
    }
    const boxesOut =
      precomputedBoxes ??
      resolve(
        options["boxes-out"] ??
          (options.out
            ? options.out.replace(/\.json$/i, "") + ".boxes.json"
            : `${options.model}.render-boxes.json`),
      );
    if (!precomputedBoxes) copyFileSync(tempBoxes, boxesOut);
    const boxes = readJson(precomputedBoxes ?? tempBoxes) as unknown as Json[];
    const boxById = new Map<string, Json>(
      (Array.isArray(boxes) ? boxes : []).map((box: Json) => [String(box.id), box]),
    );

    const modelElements = collectModelElements(component.root);
    const chromeElements = bodySubtreeElements(
      chrome,
      (options.alignment ?? "identity") === "identity",
    ).filter((element: Json) => element.rendered === true);
    const alignment = alignElements(
      modelAlignmentElements(modelElements),
      chromeAlignmentElements(chromeElements),
      options.alignment ?? "identity",
    );
    const rows: Json[] = [];
    let rendererMissing = 0;
    for (const pair of alignment.pairs) {
      if (!pair.tagMatch) continue;
      const element = modelElements[pair.modelIndex];
      const oracle = chromeElements[pair.chromeIndex];
      const oracleRect = oracle.rect ?? {};
      const oracleVisible =
        oracle.rendered === true && numeric(oracleRect.width) > 0 && numeric(oracleRect.height) > 0;
      if (!oracleVisible) continue;
      const actual = boxById.get(String(element.id));
      if (!actual) {
        rendererMissing += 1;
        rows.push({
          nodeId: element.id,
          tag: element.tag,
          missingRendererBox: true,
          oracle: oracleRect,
          alignmentConfidence: pair.confidence,
        });
        continue;
      }
      const deltas = Object.fromEntries(
        ["x", "y", "width", "height"].map((axis) => [
          axis,
          numeric(actual[axis]) - numeric(oracleRect[axis]),
        ]),
      );
      const maxAbsDelta = Math.max(
        ...Object.values(deltas).map((value) => Math.abs(value as number)),
      );
      rows.push({
        nodeId: element.id,
        tag: element.tag,
        modelIndex: pair.modelIndex,
        chromeIndex: oracle.index,
        deltas,
        maxAbsDelta,
        within2px: maxAbsDelta <= 2,
        within4px: maxAbsDelta <= 4,
        renderer: { x: actual.x, y: actual.y, width: actual.width, height: actual.height },
        oracle: oracleRect,
        alignmentConfidence: pair.confidence,
      });
    }
    const compared = rows.filter((row) => !row.missingRendererBox);
    const axisShare = (threshold: number) => {
      const out: Json = {};
      for (const axis of ["x", "y", "width", "height"]) {
        const count = compared.filter((row) => Math.abs(row.deltas[axis]) <= threshold).length;
        out[axis] = { count, share: compared.length ? count / compared.length : 0 };
      }
      const all = compared.filter((row) => row.maxAbsDelta <= threshold).length;
      out.all = { count: all, share: compared.length ? all / compared.length : 0 };
      return out;
    };
    const worst = [...compared]
      .sort((a, b) => b.maxAbsDelta - a.maxAbsDelta)
      .slice(0, 20)
      .map((row) => ({
        nodeId: row.nodeId,
        tag: row.tag,
        maxAbsDelta: row.maxAbsDelta,
        deltas: row.deltas,
        renderer: row.renderer,
        oracle: row.oracle,
      }));
    const report = {
      model: options.model,
      chrome: options.chrome,
      component: options.component,
      viewport: { width, height },
      boxes: boxesOut,
      alignment: {
        mode: alignment.mode,
        modelElements: alignment.modelElements,
        chromeElements: alignment.chromeElements,
        paired: alignment.paired,
        unpairedModel: alignment.unpairedModel,
        unpairedChrome: alignment.unpairedChrome,
        tagMismatches: alignment.tagMismatches.length,
        lowConfidence: alignment.lowConfidence.length,
        meanConfidence: alignment.meanConfidence,
      },
      summary: {
        visibleOracleElements: rows.length,
        compared: compared.length,
        rendererMissing,
        within2px: axisShare(2),
        within4px: axisShare(4),
      },
      worst,
      rows,
    };
    const output = JSON.stringify(report, null, 2);
    if (options.out) writeFileSync(options.out, `${output}\n`);
    const pct = (share: number) => `${(share * 100).toFixed(1)}%`;
    console.log(
      `geometry compared ${compared.length}/${rows.length}; within 2px all ${pct(report.summary.within2px.all.share)} (x ${pct(report.summary.within2px.x.share)}, y ${pct(report.summary.within2px.y.share)}, width ${pct(report.summary.within2px.width.share)}, height ${pct(report.summary.within2px.height.share)}); within 4px all ${pct(report.summary.within4px.all.share)}; paired ${alignment.paired}/${alignment.modelElements}; tag mismatches ${alignment.tagMismatches.length}; low confidence ${alignment.lowConfidence.length}`,
    );
    for (const row of worst.slice(0, 10)) {
      console.log(
        `worst ${row.tag} ${row.nodeId}: max ${row.maxAbsDelta.toFixed(2)}px deltas=${JSON.stringify(row.deltas)}`,
      );
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

main();
