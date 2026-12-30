import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { DROPPED_REFERENCE_CSS, WATCH_DROPPED_CSS } from "./dropped-css.js";
import { stageCellFontAssets } from "./cell-fonts.js";
import { stageCellImageAssets } from "./cell-images.js";
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { Ajv2020 } from "ajv/dist/2020.js";
import {
  adapterRoot,
  askModel,
  cellFileName,
  repoRoot,
  validatorBinary,
  type Json,
} from "./cells.js";
import { ChromeCdp, chromeExecutable, type ChromePage } from "./chrome.js";
import { parsedExpression, type UnparsedDeclarations } from "./unparsed.js";
import {
  CELLS_DIR,
  cellSetEntries,
  fixtureReference,
  hasOwnFiles,
  loadCell,
  SPECS_DIR,
  type StoredCell,
} from "./fixture-store.js";
import {
  elementScrollScript,
  resolvedRenderColorScheme,
  SETTLE_STYLE_ANIMATIONS,
} from "./render-page.js";
import {
  colorBounds,
  colorDistance,
  decodePng,
  equalRegions,
  hexColor,
  nearestColor,
  sample,
  type PngImage,
  type Rect,
} from "./png.js";

type Assertion = Json;
type Action = Json;

function readJson(path: string): Json {
  return JSON.parse(readFileSync(path, "utf8")) as Json;
}

function jsonScript(value: unknown): string {
  return JSON.stringify(value).replaceAll("<", "\\u003c");
}

function stageStyle(stage: Rect): string {
  return `position:absolute;left:${stage.x}px;top:${stage.y}px;width:${stage.width}px;height:${stage.height}px;overflow:hidden;margin:0;padding:0;border:0;`;
}

// A 1px marker in the bottom-right viewport corner, outside every stage, and one beside the
// top and the bottom row of each stage, just past its right edge. Before each screenshot they
// get a fresh colour; a capture counts only if every marker shows that colour, which proves
// the image is a frame Chrome produced after the page rendered and after every action ran,
// with the tiles of every stage painted: a stage is smaller than a tile, so each tile that
// holds part of a stage holds the end of one of its rows. Without this proof a blank or stale
// frame passes every regionEqual assertion, because empty stages are equal.
const CAPTURE_TOKEN_ID = "dui-capture-token";
const CAPTURE_PROOF_TIMEOUT_MS = 10000;
const CAPTURE_MARK_CLASS = "dui-capture-mark";
let captureSequence = 0;

/** The places of the stage markers: beside the top and bottom row of each stage. */
function captureMarks(view: Json): [x: number, y: number][] {
  const marks: [number, number][] = [];
  for (const stage of [view.targetStage, view.referenceStage, view.baselineStage] as Rect[]) {
    const x = stage.x + stage.width;
    if (x >= view.width) continue;
    for (const y of [stage.y, stage.y + stage.height - 1])
      if (y >= 0 && y < view.height) marks.push([x, y]);
  }
  return marks;
}

function nextCaptureToken(): [number, number, number, number] {
  captureSequence += 1;
  // Red channel 1 keeps the token away from white, black and every asserted colour.
  return [1, (captureSequence >> 8) & 255, captureSequence & 255, 255];
}

async function provenScreenshot(
  cdp: ChromeCdp,
  page: ChromePage,
  marks: [x: number, y: number][],
): Promise<{ png: Buffer; image: PngImage; token: string; staleFrames: string[] }> {
  const token = nextCaptureToken();
  const css = `rgb(${token[0]},${token[1]},${token[2]})`;
  const marked = await cdp.evaluate(
    page,
    `(() => { const token = document.getElementById(${JSON.stringify(CAPTURE_TOKEN_ID)}); const marks = document.getElementsByClassName(${JSON.stringify(CAPTURE_MARK_CLASS)}); if (!token || marks.length !== ${marks.length}) return false; for (const mark of [token, ...marks]) mark.style.background = ${JSON.stringify(css)}; return new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true)))); })()`,
    true,
  );
  if (!marked) throw new Error("capture token is missing from the page");
  const deadline = Date.now() + CAPTURE_PROOF_TIMEOUT_MS;
  // The first wrong marker colour of each rejected frame: white means the marker's tile was not
  // painted, black (the markers' initial colour) means an older frame of this page.
  const staleFrames: string[] = [];
  for (;;) {
    const png = await cdp.screenshot(page);
    const image = decodePng(png);
    const places: [number, number][] = [[image.width - 1, image.height - 1], ...marks];
    const stale = places
      .map(([x, y]) => sample(image, x, y))
      .find((actual) => colorDistance(actual, token) !== 0);
    if (!stale) return { png, image, token: token.slice(0, 3).join(","), staleFrames };
    staleFrames.push(stale.slice(0, 3).join(","));
    if (Date.now() > deadline) {
      throw new Error(
        `capture never showed the rendered frame: corner pixels ${staleFrames.join(" | ")}, expected ${token.slice(0, 3).join(",")}`,
      );
    }
    await performAction(cdp, page, { type: "waitFrame" });
  }
}

function pageHtml(model: Json, spec: Json, view: Json, browserJs: string): string {
  const input = { ...spec.input, ...view.input };
  return (
    `<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;padding:0;background:#ffffff;width:100%;height:100%;}
.dui-overlay>*{grid-area:1/1;}
</style></head><body>` +
    `<div id="dui-target" style="${stageStyle(view.targetStage)}"></div>` +
    `<div id="reference" style="${stageStyle(view.referenceStage)}">${view.referenceHtml}</div>` +
    `<div id="baseline" style="${stageStyle(view.baselineStage)}">${view.baselineHtml}</div>` +
    `<div id="${CAPTURE_TOKEN_ID}" style="position:fixed;right:0;bottom:0;width:1px;height:1px;margin:0;padding:0;border:0;background:#000000;pointer-events:none;z-index:2147483647"></div>` +
    captureMarks(view)
      .map(
        ([x, y]) =>
          `<div class="${CAPTURE_MARK_CLASS}" style="position:fixed;left:${x}px;top:${y}px;width:1px;height:1px;margin:0;padding:0;border:0;background:#000000;pointer-events:none;z-index:2147483647"></div>`,
      )
      .join("") +
    `<script type="application/json" id="dui-model">${jsonScript(model)}</script>` +
    `<script type="application/json" id="dui-input">${jsonScript(input)}</script>` +
    `<script>${elementScrollScript}</script><script>${WATCH_DROPPED_CSS}</script>` +
    `<script>${browserJs}</script>` +
    "</body></html>"
  );
}

async function performAction(cdp: ChromeCdp, page: ChromePage, action: Action): Promise<void> {
  if (action.type === "mouseMove") {
    await cdp.send(
      "Input.dispatchMouseEvent",
      { type: "mouseMoved", x: action.x, y: action.y },
      page.sessionId,
    );
  } else if (action.type === "mouseDown") {
    await cdp.send(
      "Input.dispatchMouseEvent",
      { type: "mousePressed", x: action.x, y: action.y, button: "left", buttons: 1, clickCount: 1 },
      page.sessionId,
    );
  } else if (action.type === "mouseUp") {
    await cdp.send(
      "Input.dispatchMouseEvent",
      {
        type: "mouseReleased",
        x: action.x,
        y: action.y,
        button: "left",
        buttons: 0,
        clickCount: 1,
      },
      page.sessionId,
    );
  } else if (action.type === "wheel") {
    await cdp.send(
      "Input.dispatchMouseEvent",
      {
        type: "mouseWheel",
        x: action.x,
        y: action.y,
        deltaX: action.deltaX ?? 0,
        deltaY: action.deltaY ?? 0,
      },
      page.sessionId,
    );
  } else if (action.type === "click") {
    await performAction(cdp, page, { type: "mouseMove", x: action.x, y: action.y });
    await performAction(cdp, page, { type: "mouseDown", x: action.x, y: action.y });
    await performAction(cdp, page, { type: "mouseUp", x: action.x, y: action.y });
  } else if (action.type === "setEmulatedMedia") {
    await cdp.send(
      "Emulation.setEmulatedMedia",
      { features: [{ name: action.name, value: action.value }] },
      page.sessionId,
    );
  } else if (action.type === "evaluate") {
    await cdp.evaluate(page, String(action.expression), true);
  } else if (action.type === "setMotionTime") {
    const ok = await cdp.evaluate(
      page,
      `window.__duiRenderWeb.setMotionTime(${JSON.stringify(action.id)},${Number(action.time)})`,
    );
    if (!ok) throw new Error(`motion ${action.id} was not started`);
  } else if (action.type === "waitFrame") {
    await cdp.evaluate(
      page,
      "new Promise((resolve) => requestAnimationFrame(() => resolve(true)))",
      true,
    );
  } else {
    throw new Error(`unknown action ${action.type}`);
  }
}

function assertPixels(image: PngImage, assertion: Assertion, errors: string[]): void {
  if (assertion.type === "regionEqual") {
    const result = equalRegions(
      image,
      assertion.target as Rect,
      assertion.reference as Rect,
      assertion.tolerance ?? 2,
    );
    if (!result.equal) {
      errors.push(
        `regionEqual: ${result.differentPixels}/${result.totalPixels} pixels differ, max channel difference ${result.maxChannelDifference}`,
      );
    }
  } else if (assertion.type === "regionsDiffer") {
    const result = equalRegions(
      image,
      assertion.reference as Rect,
      assertion.baseline as Rect,
      assertion.tolerance ?? 2,
    );
    const minimum = assertion.minDifferentPixels ?? 1;
    if (result.differentPixels < minimum) {
      errors.push(
        `regionsDiffer: only ${result.differentPixels} differing pixels, expected at least ${minimum}`,
      );
    }
  } else if (assertion.type === "pixel") {
    const actual = sample(image, assertion.x, assertion.y);
    const expected = hexColor(assertion.color);
    const distance = colorDistance(actual, expected);
    if (distance > (assertion.tolerance ?? 2)) {
      errors.push(
        `pixel ${assertion.x},${assertion.y}: got ${actual.join(",")}, expected ${expected.join(",")}, distance ${distance}`,
      );
    }
  } else if (assertion.type === "rectColor") {
    const bounds = colorBounds(image, hexColor(assertion.color), assertion.colorTolerance ?? 0);
    if (!bounds) {
      const nearest = nearestColor(image, hexColor(assertion.color));
      errors.push(
        `rectColor: color ${assertion.color} not found` +
          (nearest
            ? `; nearest ${nearest.color.join(",")} at ${nearest.x},${nearest.y}, distance ${nearest.distance}`
            : ""),
      );
    } else {
      for (const key of ["x", "y", "width", "height"] as const) {
        if (assertion[key] !== undefined && bounds[key] !== assertion[key]) {
          errors.push(
            `rectColor ${assertion.color}: ${key} is ${bounds[key]}, expected ${assertion[key]}`,
          );
        }
      }
    }
  } else {
    errors.push(`unknown assertion ${assertion.type}`);
  }
}

/**
 * Chrome rasterizes a box turned in 3D a little differently at different places on the page,
 * so a cell whose spec asks for it captures its reference and its baseline in turn at the
 * target's place: each is moved there while the other stages are hidden, and its pixels are
 * copied back to its own stage of the picture the assertions read.
 */
async function captureStagesInTurn(
  cdp: ChromeCdp,
  page: ChromePage,
  view: Json,
  first: PngImage,
): Promise<{ image: PngImage; shots: [string, Buffer][]; staleFrames: string[] }> {
  const image = { ...first, data: Uint8Array.from(first.data) };
  const shots: [string, Buffer][] = [];
  const staleFrames: string[] = [];
  const place = view.targetStage as Rect;
  for (const [id, stage] of [
    ["reference", view.referenceStage],
    ["baseline", view.baselineStage],
  ] as [string, Rect][]) {
    const moved = await cdp.evaluate(
      page,
      `(() => { const ids = ["dui-target", "reference", "baseline"]; for (const id of ids) { const el = document.getElementById(id); if (!el) return false; el.style.visibility = id === ${JSON.stringify(id)} ? "visible" : "hidden"; } const el = document.getElementById(${JSON.stringify(id)}); el.style.left = "${place.x}px"; el.style.top = "${place.y}px"; return new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true)))); })()`,
      true,
    );
    if (!moved) throw new Error("a stage is missing from the page");
    const shot = await provenScreenshot(cdp, page, captureMarks(view));
    staleFrames.push(...shot.staleFrames);
    shots.push([id, shot.png]);
    for (let y = 0; y < stage.height; y += 1) {
      const from = ((place.y + y) * shot.image.width + place.x) * 4;
      const to = ((stage.y + y) * image.width + stage.x) * 4;
      image.data.set(shot.image.data.subarray(from, from + stage.width * 4), to);
    }
  }
  return { image, shots, staleFrames };
}

async function checkCell(
  cell: string,
  stored: StoredCell,
  cdp: ChromeCdp,
  browserJs: string,
  outRoot: string,
  strict: boolean,
): Promise<{ cell: string; captures: string[]; staleFrames: string[] }> {
  const file = cellFileName(cell);
  const { model, spec } = stored;
  assert.equal(spec.cell, cell);
  const captures: string[] = [];
  const staleFrames: string[] = [];
  const errors: string[] = [];
  // The test fonts a model's faces name, and the pictures its images name, are served from
  // a folder of archive assets.
  const assets = join(outRoot, "assets");
  const fonts = stageCellFontAssets(model, assets);
  const pictures = stageCellImageAssets(model, assets);
  const fontBase = fonts || pictures ? pathToFileURL(`${assets}/`).href : undefined;
  for (const view of spec.views as Json[]) {
    const input = { ...spec.input, ...view.input, ...(fontBase ? { assetBaseUrl: fontBase } : {}) };
    const page = await cdp.page(view.width, view.height, resolvedRenderColorScheme(model, input));
    try {
      const html = pageHtml(model, { ...spec, input }, { ...view, input }, browserJs);
      const htmlPath = join(outRoot, "html", `${file}.${view.width}x${view.height}.html`);
      mkdirSync(join(outRoot, "html"), { recursive: true });
      writeFileSync(htmlPath, html);
      await cdp.navigate(page, pathToFileURL(htmlPath).href);
      const ready = await cdp.evaluate(page, "window.__duiRenderReady === true");
      if (!ready) throw new Error("renderer did not report ready");
      await cdp.evaluate(page, "window.__duiRenderSettled ?? Promise.resolve(true)", true);
      // The reference's own font faces load as the browser lays it out.
      await cdp.evaluate(page, "document.fonts.ready.then(() => true)", true);
      for (const action of (view.actions ?? []) as Action[]) await performAction(cdp, page, action);
      await performAction(cdp, page, { type: "waitFrame" });
      await cdp.evaluate(page, SETTLE_STYLE_ANIMATIONS, true);
      // A supported cell proves nothing with a declaration the browser dropped.
      if (strict) {
        if (spec.requireResolved) {
          const reasons = (await cdp.evaluate(
            page,
            "window.__duiRenderWeb.unresolvedReasons()",
          )) as string[];
          for (const reason of reasons)
            errors.push(`${view.width}x${view.height} unresolved: ${reason}`);
        }
        const target = (await cdp.evaluate(page, "window.__duiDroppedCss ?? []")) as string[];
        const reference = (await cdp.evaluate(page, DROPPED_REFERENCE_CSS)) as string[];
        for (const text of target)
          errors.push(
            `${view.width}x${view.height} the renderer wrote ${text}, which the browser drops`,
          );
        for (const text of reference)
          errors.push(
            `${view.width}x${view.height} the ${text} is a declaration the browser drops`,
          );
      }
      const proven = await provenScreenshot(cdp, page, captureMarks(view));
      const { png } = proven;
      let { image } = proven;
      if (proven.staleFrames.length) {
        staleFrames.push(`${cell} ${view.width}x${view.height}`);
        console.error(
          `${cell} ${view.width}x${view.height}: rejected ${proven.staleFrames.length} screenshot(s) that did not show the rendered frame (marker ${proven.staleFrames.join(" | ")}, expected ${proven.token})`,
        );
      }
      const capturePath = join(outRoot, "captures", `${file}.${view.width}x${view.height}.png`);
      mkdirSync(join(outRoot, "captures"), { recursive: true });
      writeFileSync(capturePath, png);
      captures.push(capturePath);
      if (spec.capture?.stagesInTurn === true) {
        const turn = await captureStagesInTurn(cdp, page, view, image);
        image = turn.image;
        staleFrames.push(...turn.staleFrames.map((frame) => `${cell} ${frame}`));
        for (const [stage, shot] of turn.shots) {
          const shotPath = capturePath.replace(/\.png$/, `.${stage}.png`);
          writeFileSync(shotPath, shot);
          captures.push(shotPath);
        }
      }
      if (image.width !== view.width || image.height !== view.height) {
        errors.push(
          `capture size ${image.width}x${image.height}, expected ${view.width}x${view.height}`,
        );
      }
      const viewErrors: string[] = [];
      for (const assertion of (view.assertions ?? []) as Assertion[])
        assertPixels(image, assertion, viewErrors);
      for (const error of viewErrors) errors.push(`${view.width}x${view.height} ${error}`);
    } catch (error) {
      errors.push(error instanceof Error ? error.message : String(error));
    } finally {
      await cdp.closePage(page);
    }
  }
  if (errors.length) throw new Error(`${cell}:\n${errors.map((error) => `  ${error}`).join("\n")}`);
  return { cell, captures, staleFrames };
}

/**
 * Deletes a cell's page and captures once its outcome is the expected one, so a run keeps
 * only the pictures of the cells that fail it.
 */
function dropCellOutput(outRoot: string, cell: string, spec: Json): void {
  const file = cellFileName(cell);
  for (const view of (spec.views ?? []) as Json[]) {
    const name = `${file}.${view.width}x${view.height}`;
    rmSync(join(outRoot, "html", `${name}.html`), { force: true });
    rmSync(join(outRoot, "captures", `${name}.png`), { force: true });
  }
  if (spec.capture?.stagesInTurn !== true) return;
  // The stages captured in turn sit beside the capture as `<name>.<stage>.png`.
  const captures = join(outRoot, "captures");
  for (const entry of readdirSync(captures))
    if (entry.startsWith(`${file}.`)) rmSync(join(captures, entry), { force: true });
}

function validateColumn(cells: string[]): void {
  const schema = readJson(resolve(repoRoot, "rules/render/schema.json"));
  const columnPath = resolve(repoRoot, "rules/render/web.json");
  const column = readJson(columnPath);
  const ajv = new Ajv2020({ allErrors: true, strict: true, strictRequired: false });
  const validate = ajv.compile(schema as object);
  if (!validate(column))
    throw new Error(`rules/render/web.json: ${ajv.errorsText(validate.errors)}`);
  const rows = column.cells as Json[];
  const seen = new Set<string>();
  for (const row of rows) {
    if (seen.has(row.cell)) throw new Error(`duplicate column cell ${row.cell}`);
    seen.add(row.cell);
  }
  const missing = cells.filter((cell) => !seen.has(cell));
  const extra = [...seen].filter((cell) => !cells.includes(cell));
  if (missing.length || extra.length) {
    throw new Error(
      `column cell list mismatch: missing ${missing.length}, extra ${extra.length}\n${missing.slice(0, 10).join("\n")}${extra.length ? `\nextra:\n${extra.slice(0, 10).join("\n")}` : ""}`,
    );
  }
}

/**
 * Every stored fixture belongs to a column row that names it, in exactly one form: a file of a
 * cell that has no row, a set entry left behind, or a cell in both forms fails the run.
 */
function checkStoredForms(rows: Json[], sets: ReturnType<typeof cellSetEntries>): void {
  const named = new Map(
    rows.filter((row) => typeof row.fixture === "string").map((row) => [row.cell as string, row]),
  );
  const errors: string[] = [];
  for (const [cell, row] of named) {
    const set = sets.get(cell)?.file;
    if (set && hasOwnFiles(cell)) errors.push(`${cell}: stored both in its own files and a set`);
    if (row.fixture !== fixtureReference(cell, set))
      errors.push(
        `${cell}: the column names ${String(row.fixture)}, stored as ${fixtureReference(cell, set)}`,
      );
  }
  for (const cell of sets.keys())
    if (!named.has(cell)) errors.push(`${cell}: a stale cell set entry`);
  const byFile = new Map([...named.keys()].map((cell) => [cellFileName(cell), cell]));
  for (const dir of [CELLS_DIR, SPECS_DIR])
    for (const file of readdirSync(dir).filter((name) => name.endsWith(".json")))
      if (!byFile.has(file)) errors.push(`${dir}/${file}: a stale fixture file`);
  if (errors.length)
    throw new Error(`stored fixtures disagree with the column:\n${errors.join("\n")}`);
}

/** Fixture paths the validator takes in one command. */
const VALIDATE_BATCH = 500;

/**
 * Reads the fixtures of the cells to check, in either stored form, after the stored forms are
 * found to agree with the column, and validates their models.
 */
function loadValidFixtures(
  cells: string[],
  rows: Json[],
  outRoot: string,
): Map<string, StoredCell> {
  const sets = cellSetEntries();
  checkStoredForms(rows, sets);
  const stored = new Map(cells.map((cell) => [cell, loadCell(cell, sets)]));
  // The validator reads files: a cell from a set is written out to a file of its own first.
  const modelsDir = join(outRoot, "models");
  rmSync(modelsDir, { recursive: true, force: true });
  mkdirSync(modelsDir, { recursive: true });
  const fixturePaths = cells.map((cell) => {
    const entry = stored.get(cell);
    if (!entry?.inSet) return resolve(CELLS_DIR, cellFileName(cell));
    const path = join(modelsDir, cellFileName(cell));
    writeFileSync(path, JSON.stringify(entry.model));
    return path;
  });
  // In batches: thousands of paths at once pass the system's limit on a command's arguments.
  for (let start = 0; start < fixturePaths.length; start += VALIDATE_BATCH) {
    const batch = fixturePaths.slice(start, start + VALIDATE_BATCH);
    const validation = JSON.parse(
      execFileSync(validatorBinary, ["validate", ...batch], {
        encoding: "utf8",
        maxBuffer: 32 * 1024 * 1024,
      }),
    ) as Json;
    if (!validation.ok) throw new Error(`fixture validation failed: ${JSON.stringify(validation)}`);
  }
  return stored;
}

/**
 * The cells among `cells` whose value Chrome was found not to parse but parses now: each is
 * a failure, since a Chrome picture can prove it again (`unproven-cells.json`).
 */
async function parsedNow(
  cells: string[],
  unparsed: UnparsedDeclarations,
  browserFor: (kind: "hidden") => Promise<ChromeCdp>,
): Promise<string[]> {
  if (!cells.some((cell) => unparsed[cell])) return [];
  const cdp = await browserFor("hidden");
  const page = await cdp.page(100, 100);
  try {
    const parsed = (await cdp.evaluate(page, parsedExpression(cells, unparsed))) as string[];
    for (const message of parsed) console.error(message);
    return parsed;
  } finally {
    await cdp.closePage(page);
  }
}

async function main(): Promise<void> {
  const args = process.argv.slice(2);
  const workersIndex = args.indexOf("--workers");
  const workers = workersIndex < 0 ? 2 : Number(args[workersIndex + 1]);
  if (!Number.isInteger(workers) || workers < 1 || workers > 4)
    throw new Error("--workers must be an integer from 1 to 4");
  const cellIndex = args.indexOf("--cell");
  const selected = cellIndex >= 0 ? [args[cellIndex + 1]] : [];
  const limitIndex = args.indexOf("--limit");
  const limit = limitIndex >= 0 ? Number(args[limitIndex + 1]) : undefined;
  const offsetIndex = args.indexOf("--offset");
  const offset = offsetIndex >= 0 ? Number(args[offsetIndex + 1]) : 0;
  const { cells: derived, unparsedByChrome } = askModel("cells") as {
    cells: string[];
    unparsedByChrome: UnparsedDeclarations;
  };
  validateColumn(derived);
  const column = readJson(resolve(repoRoot, "rules/render/web.json"));
  const rows = column.cells as Json[];
  const rowByCell = new Map(rows.map((row) => [row.cell as string, row]));
  // `gpui-pictures cells` writes the verdicts. A cell that dui draws unlike Chrome, or that
  // shows no effect, has a page here all the same, and its assertions must go on passing.
  const supported = new Set(
    rows
      .filter(
        (row) =>
          row.status === "supported" ||
          row.reason === "picture-check-failed" ||
          row.reason === "equality-only",
      )
      .map((row) => row.cell as string),
  );
  const matchIndex = args.indexOf("--match");
  const match = matchIndex >= 0 ? new RegExp(args[matchIndex + 1]) : undefined;
  // `--shard 2/3`: the second of three interleaved parts, so that parts of one run check
  // every cell once between them and cost about the same.
  const shardIndex = args.indexOf("--shard");
  const [shard, shards] = shardIndex >= 0 ? args[shardIndex + 1].split("/").map(Number) : [1, 1];
  if (!(shards >= 1 && shard >= 1 && shard <= shards)) throw new Error("--shard is i/n");
  let cells = selected.length ? selected : derived;
  if (match) cells = cells.filter((cell) => match.test(cell));
  cells = cells.filter((_, index) => index % shards === shard - 1);
  cells = cells.slice(offset, limit === undefined ? undefined : offset + limit);
  if (!cells.length) throw new Error("no cells selected");
  for (const cell of cells) {
    if (!derived.includes(cell)) throw new Error(`unknown cell ${cell}`);
  }
  const executableCells = cells.filter((cell) => {
    const row = rowByCell.get(cell);
    return row?.status === "supported" || typeof row?.fixture === "string";
  });
  const executable = new Set(executableCells);
  const outRoot = resolve(adapterRoot, "out");
  const stored = loadValidFixtures(executableCells, rows, outRoot);
  const browserJs = readFileSync(resolve(adapterRoot, "dist/browser.js"), "utf8");
  // Each run keeps only its own pictures, of the cells that fail it.
  rmSync(join(outRoot, "html"), { recursive: true, force: true });
  rmSync(join(outRoot, "captures"), { recursive: true, force: true });
  mkdirSync(outRoot, { recursive: true });
  // A cell's fixture spec can require a capture browser whose scrollbars differ from the
  // hidden default: scroll-indicator effects are invisible when scrollbars are hidden.
  const captureScrollbars = new Map<string, "hidden" | "classic">();
  for (const cell of executableCells) {
    const spec = stored.get(cell)?.spec ?? {};
    captureScrollbars.set(cell, spec.capture?.scrollbarType === "classic" ? "classic" : "hidden");
  }
  console.log(
    JSON.stringify({
      renderer: chromeExecutable(),
      cells: cells.length,
      executable: executableCells.length,
    }),
  );
  const browsers = new Map<string, Promise<ChromeCdp>>();
  // Four pages in one Chrome left two of them waiting until their commands timed out, almost all
  // the time, on a CI runner. Two pages did not, so each pair of workers has its own browser.
  const browserFor = (kind: "hidden" | "classic", pair = 0): Promise<ChromeCdp> => {
    const key = `${kind}-${pair}`;
    const existing = browsers.get(key);
    if (existing) return existing;
    const launched = ChromeCdp.launch({ scrollbars: kind });
    browsers.set(key, launched);
    return launched;
  };
  const failures: string[] = [];
  const supportedPassed: string[] = [];
  const placeholderOnlyPassed: string[] = [];
  const unsupportedConfirmed: string[] = [];
  const unsupportedWithoutFixture: string[] = [];
  const staleFrames: string[] = [];
  // A capture that never proved it shows the rendered page is not evidence about the cell, so it
  // fails the run even for a cell whose assertions are expected to fail.
  const isTransportFailure = (message: string) =>
    message.includes("CDP timeout") ||
    message.includes("WebSocket") ||
    message.includes("Target closed") ||
    message.includes("capture never showed the rendered frame") ||
    message.includes("capture token is missing");
  try {
    failures.push(...(await parsedNow(cells, unparsedByChrome, browserFor)));
    let next = 0;
    const worker = async (pair: number) => {
      while (next < cells.length) {
        const index = next;
        next += 1;
        const cell = cells[index];
        const row = rowByCell.get(cell);
        if (!row) throw new Error(`missing column row ${cell}`);
        if (!executable.has(cell)) {
          unsupportedWithoutFixture.push(cell);
          continue;
        }
        const expectedSupported = supported.has(cell);
        const fixture = stored.get(cell);
        if (!fixture) throw new Error(`missing fixture ${cell}`);
        const cdp = await browserFor(captureScrollbars.get(cell) ?? "hidden", pair);
        try {
          let result;
          try {
            result = await checkCell(cell, fixture, cdp, browserJs, outRoot, expectedSupported);
          } catch (error) {
            if (!(error instanceof Error) || !error.message.includes("CDP timeout")) throw error;
            console.error(`${cell}: retrying once after a CDP timeout`);
            result = await checkCell(cell, fixture, cdp, browserJs, outRoot, expectedSupported);
          }
          staleFrames.push(...result.staleFrames);
          if (expectedSupported) {
            supportedPassed.push(result.cell);
            if (!result.staleFrames.length) dropCellOutput(outRoot, cell, fixture.spec);
          } else if (row.reason === "placeholder-only") {
            placeholderOnlyPassed.push(result.cell);
            if (!result.staleFrames.length) dropCellOutput(outRoot, cell, fixture.spec);
          } else {
            failures.push(`${cell}: marked unsupported but its assertions passed`);
            console.error(failures.at(-1));
          }
          if (cells.length === 1) console.log(JSON.stringify(result));
        } catch (error) {
          const message = error instanceof Error ? error.message : String(error);
          if (
            !expectedSupported &&
            row.reason === "assertion-failed" &&
            !isTransportFailure(message)
          ) {
            unsupportedConfirmed.push(cell);
            dropCellOutput(outRoot, cell, fixture.spec);
          } else {
            failures.push(message);
            console.error(failures.at(-1));
          }
        }
      }
    };
    await Promise.all(
      Array.from({ length: Math.min(workers, cells.length) }, (_, index) =>
        worker(Math.floor(index / 2)),
      ),
    );
  } finally {
    const settled = await Promise.allSettled(browsers.values());
    for (const entry of settled) {
      if (entry.status === "fulfilled") await entry.value.close();
    }
  }
  const summary = {
    ok: failures.length === 0,
    cells: cells.length,
    checked: executableCells.length,
    supportedPassed: supportedPassed.length,
    placeholderOnlyPassed: placeholderOnlyPassed.length,
    unsupportedConfirmed: unsupportedConfirmed.length,
    unsupportedWithoutFixture: unsupportedWithoutFixture.length,
    failed: failures.length,
    staleFramesRejected: staleFrames.length,
  };
  console.log(JSON.stringify(summary));
  if (failures.length) process.exitCode = 1;
}
await main();
