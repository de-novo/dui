// Machine-readable ledger for the 16 web cells in the v1 style-mapping checklist.
// Reads pinned measurements and fixture sources. Does not capture, write inputs,
// or treat the restrictive image.fit trial as the verdict.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { PNG } from "pngjs";

const here = dirname(fileURLToPath(import.meta.url));
const args = new Map();
const argv = process.argv.slice(2);
for (let i = 0; i < argv.length; i++) {
  const arg = argv[i];
  if (!arg.startsWith("--")) continue;
  const key = arg.slice(2);
  const next = argv[i + 1];
  if (!next || next.startsWith("--")) args.set(key, true);
  else {
    args.set(key, next);
    i++;
  }
}

function findRoot(start) {
  let dir = resolve(start);
  for (let i = 0; i < 8; i++) {
    if (existsSync(join(dir, "experiments/wrapper-followup/web-measure/evidence/results.json"))) return dir;
    const parent = dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  throw Error("repo root not found from " + start);
}

const root = resolve(args.get("root") || findRoot(here));
const measureDir = join(root, "experiments/wrapper-followup/web-measure/evidence");
const recheckPath = join(root, "experiments/wrapper-followup/image-recheck/results.json");
const modelsDir = join(root, "experiments/run39-rule-fixtures/evidence/models");
const fixturesPath = join(root, "experiments/run39-rule-fixtures/fixtures.mjs");
const cardPath = join(root, "apps/canvas/src/features/model/modelDocument.ts");
const rawDir = join(measureDir, "raw");
const outPath = resolve(args.get("out") || join(here, "diagnostics.json"));
const check = args.has("check");
const channelDelta = 20;
const nonblankMin = 20;
const negativeMin = 30;
const widths = ["390", "1440"];
const lossIds = [
  "text.run",
  "control.edit",
  "control.action",
  "list.items",
  "navigation.destination",
  "style.default",
  "length.resolve",
];
const checklistWhole = {
  "flow.block": [0, 0],
  "flow.inline": [0, 0],
  "layout.axis": [0, 0],
  "layout.grid": [0, 0],
  "layout.overlay": [0, 0],
  "text.run": [2808, 2808],
  "image.fit": [0, 0],
  "control.edit": [1332, 1332],
  "control.action": [960, 960],
  "list.items": [4583, 4583],
  "scroll.axis": [0, 0],
  "navigation.destination": [623, 623],
  "style.winner": [0, 0],
  "style.default": [2352, 2352],
  "length.resolve": [2832, 1152],
  "paint.order": [0, 0],
};

const failures = [];
function fail(message) {
  failures.push(message);
}

function sha256(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}
function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}
function integer(value, label) {
  if (!Number.isInteger(value) || value < 0) fail(`${label} is not a non-negative integer (${value})`);
  return value;
}
function lineAt(path, line) {
  return readFileSync(path, "utf8").split("\n")[line - 1] ?? "";
}
function walk(node, acc) {
  if (!node || typeof node !== "object") return;
  if (node.kind) acc.push(node);
  for (const child of node.children || []) walk(child, acc);
  if (node.root) walk(node.root, acc);
}
function nodesOf(model, componentId) {
  const component = (model.components || []).find((item) => item.id === componentId);
  const acc = [];
  if (component) walk(component, acc);
  return acc;
}
function loc(location) {
  if (!location) return null;
  return { file: location.file, line: location.line, column: location.column };
}
function styleFacts(node) {
  return (node.style || []).map((style) => ({
    property: style.property,
    kind: style.value?.kind ?? null,
    value: style.value?.value ?? null,
    unit: style.value?.unit ?? null,
    text: style.from?.text ?? null,
    location: loc(style.from?.location),
  }));
}
function unresolvedFacts(node) {
  return (node.unresolvedStyle || []).map((item) => ({
    syntax: item.syntax ?? null,
    text: item.text ?? null,
    reason: item.reason ?? null,
    location: loc(item.location),
  }));
}
function nodeFact(node) {
  return {
    id: node.id,
    kind: node.kind,
    tag: node.tag ?? null,
    location: loc(node.location),
    props: node.props ?? null,
    parts: node.parts ?? null,
    style: styleFacts(node),
    unresolved: unresolvedFacts(node),
  };
}
function probe(list, name) {
  return (list || []).find((item) => item.name === name) ?? null;
}
function sameJson(a, b) {
  return JSON.stringify(a) === JSON.stringify(b);
}

function decodePng(path) {
  return PNG.sync.read(readFileSync(path));
}
function pixelAt(image, x, y) {
  if (x < 0 || y < 0 || x >= image.width || y >= image.height) return [255, 255, 255];
  const index = 4 * (image.width * y + x);
  return [image.data[index], image.data[index + 1], image.data[index + 2]];
}
function differs(a, b) {
  return Math.max(Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]), Math.abs(a[2] - b[2])) > channelDelta;
}
function loadPair(file, width) {
  return {
    chrome: decodePng(join(rawDir, `${file}-${width}-chrome.png`)),
    candidate: decodePng(join(rawDir, `${file}-${width}-candidate.png`)),
    negative: decodePng(join(rawDir, `${file}-${width}-negative.png`)),
  };
}

const measure = readJson(join(measureDir, "results.json"));
const observations = readJson(join(measureDir, "observations.json"));
const recheck = readJson(recheckPath);
const { rows } = await import(pathToFileURL(fixturesPath).href);
if (rows.length !== 16) fail(`fixture row count ${rows.length}`);
if (!sameJson(rows.map((row) => row.id), Object.keys(checklistWhole))) {
  fail("fixture ids differ from the checklist order");
}

const cardLine = existsSync(cardPath) ? lineAt(cardPath, 90) : "";
if (existsSync(cardPath)) {
  if (!cardLine.includes("p,pre,ul,ol,dl,dd{margin:0}")) fail("card document no longer zeros p and ul margin");
  if (!cardLine.includes("button{font:inherit}")) fail("card document no longer inherits the button font");
  if (!cardLine.includes("body{margin:0;font:16px system-ui,sans-serif}")) fail("card body font rule changed");
  const tags = lineAt(cardPath, 39);
  if (!tags.includes(" button ") || tags.includes(" input ")) fail("draw allowlist no longer excludes input while admitting button");
  const draw = readFileSync(cardPath, "utf8");
  if (draw.includes("setAttribute")) fail("drawModel now copies attributes; revisit href and disabled");
} else fail("card document missing at " + cardPath);

const shell = readFileSync(fixturesPath, "utf8");
if (!shell.includes("html, body { margin: 0; background: #fff }")) fail("oracle shell margin rule changed");
if (shell.includes("p, ul") || shell.includes("ul,ol{margin")) fail("oracle shell now resets list or paragraph margin");

function countBlock(block, label) {
  if (!block) {
    fail(`${label} missing`);
    return null;
  }
  integer(block.mismatch, `${label}.mismatch`);
  integer(block.width, `${label}.width`);
  integer(block.height, `${label}.height`);
  integer(block.pixels, `${label}.pixels`);
  if (block.pixels !== block.width * block.height) fail(`${label} pixels != width*height`);
  return block.mismatch;
}
function nonblankBlock(block, label) {
  if (!block) {
    fail(`${label} nonblank missing`);
    return null;
  }
  integer(block.whole, `${label}.whole`);
  integer(block.crop, `${label}.crop`);
  return block;
}

function cellFromMeasure(row) {
  const result = measure.rows.find((item) => item.id === row.id);
  if (!result) {
    fail(`missing measure row ${row.id}`);
    return null;
  }
  const observed = observations.rows[row.id];
  const widthsOut = {};
  for (const width of widths) {
    const pixels = result.widths[width].pixels;
    const frame = pixels.whole.candidateVsChrome;
    const expected = width === "390" ? [390, 844, 329160] : [1440, 920, 1324800];
    if (frame.width !== expected[0] || frame.height !== expected[1] || frame.pixels !== expected[2]) {
      fail(`${row.id} ${width} frame ${frame.width}x${frame.height}`);
    }
    const crop = pixels.crop.candidateVsChrome;
    if (crop.width !== 360 || crop.height !== 300 || crop.pixels !== 108000) fail(`${row.id} ${width} crop`);
    for (const region of ["whole", "crop"]) {
      for (const key of ["chromeRepeat", "baselineVsChrome", "candidateVsChrome", "paired", "negativeVsChrome", "candidateVsNegative"]) {
        countBlock(pixels[region][key], `${row.id} ${width} ${region} ${key}`);
      }
    }
    const blank = pixels.nonblank;
    for (const arm of ["chrome", "repeat", "baseline", "candidate", "negative"]) nonblankBlock(blank[arm], `${row.id} ${width} ${arm}`);
    const repeat = pixels.whole.chromeRepeat.mismatch;
    const negative = pixels.whole.negativeVsChrome.mismatch;
    const againstNegative = pixels.whole.candidateVsNegative.mismatch;
    if (repeat !== 0) fail(`${row.id} ${width} repeat ${repeat}`);
    if (pixels.crop.chromeRepeat.mismatch !== 0) fail(`${row.id} ${width} crop repeat`);
    if (negative <= negativeMin) fail(`${row.id} ${width} negative ${negative} does not discriminate`);
    if (pixels.crop.negativeVsChrome.mismatch <= negativeMin) fail(`${row.id} ${width} crop negative`);
    if (againstNegative <= negativeMin) fail(`${row.id} ${width} candidate matches its negative`);
    if (pixels.crop.candidateVsNegative.mismatch <= negativeMin) fail(`${row.id} ${width} crop candidate matches negative`);
    for (const arm of ["chrome", "repeat", "candidate"]) {
      if (blank[arm].whole <= nonblankMin || blank[arm].crop <= nonblankMin) {
        fail(`${row.id} ${width} ${arm} nonblank ${blank[arm].whole}/${blank[arm].crop}`);
      }
    }
    widthsOut[width] = {
      frame: { width: frame.width, height: frame.height, pixels: frame.pixels },
      crop: { width: 360, height: 300, pixels: 108000 },
      whole: {
        repeat,
        candidateVsChrome: pixels.whole.candidateVsChrome.mismatch,
        baselineVsChrome: pixels.whole.baselineVsChrome.mismatch,
        paired: pixels.whole.paired.mismatch,
        negativeVsChrome: negative,
        candidateVsNegative: againstNegative,
      },
      cropCounts: {
        repeat: pixels.crop.chromeRepeat.mismatch,
        candidateVsChrome: pixels.crop.candidateVsChrome.mismatch,
        baselineVsChrome: pixels.crop.baselineVsChrome.mismatch,
        paired: pixels.crop.paired.mismatch,
        negativeVsChrome: pixels.crop.negativeVsChrome.mismatch,
        candidateVsNegative: pixels.crop.candidateVsNegative.mismatch,
      },
      nonblank: blank,
      replayed: result.widths[width].replayed,
      drawUnresolved: observed?.[width]?.baselineProbe?.unresolved ?? null,
    };
  }
  const whole = [widthsOut["390"].whole.candidateVsChrome, widthsOut["1440"].whole.candidateVsChrome];
  return {
    id: row.id,
    candidateArm: "product-card",
    source: "experiments/wrapper-followup/web-measure/evidence/results.json",
    verdict: whole[0] === 0 && whole[1] === 0 ? "pass" : "loss",
    wholeCandidateVsChrome: whole,
    targeted: result.targeted,
    widths: widthsOut,
  };
}

function imageFitCell() {
  if (recheck.method?.study !== "image.fit paired recheck") fail("image recheck study name");
  if (recheck.method?.archive !== "archiveDocument(html, plan) in the parent before srcdoc mount, then replay(doc, plan)") {
    fail("image recheck archive method changed");
  }
  const cell = {
    id: "image.fit",
    candidateArm: "archive",
    source: "experiments/wrapper-followup/image-recheck/results.json",
    superseded: {
      webMeasureCandidateVsChrome: null,
      restrictiveVsChrome: {},
    },
    verdict: "pass",
    wholeCandidateVsChrome: [],
    targeted: true,
    widths: {},
  };
  const first = cellFromMeasure(rows.find((row) => row.id === "image.fit"));
  cell.superseded.webMeasureCandidateVsChrome = first.wholeCandidateVsChrome;
  for (const width of widths) {
    const pixels = recheck.widths[width].pixels;
    for (const region of ["whole", "crop"]) {
      for (const key of ["chromeRepeat", "archiveVsChrome", "archiveRepeat", "negativeVsChrome", "archiveVsNegative", "restrictiveVsChrome"]) {
        countBlock(pixels[region][key], `image.fit ${width} ${region} ${key}`);
      }
    }
    const blank = pixels.nonblank;
    for (const arm of ["chrome", "repeat", "negative", "archive"]) nonblankBlock(blank[arm], `image.fit ${width} ${arm}`);
    const frame = pixels.whole.archiveVsChrome;
    const expected = width === "390" ? [390, 844, 329160] : [1440, 920, 1324800];
    if (frame.width !== expected[0] || frame.height !== expected[1] || frame.pixels !== expected[2]) {
      fail(`image.fit ${width} archive frame`);
    }
    if (pixels.crop.archiveVsChrome.width !== 360 || pixels.crop.archiveVsChrome.height !== 300) fail(`image.fit ${width} crop`);
    if (pixels.whole.chromeRepeat.mismatch !== 0 || pixels.whole.archiveRepeat.mismatch !== 0) {
      fail(`image.fit ${width} repeat`);
    }
    if (pixels.crop.chromeRepeat.mismatch !== 0 || pixels.crop.archiveRepeat.mismatch !== 0) fail(`image.fit ${width} crop repeat`);
    if (pixels.whole.negativeVsChrome.mismatch <= negativeMin || pixels.whole.archiveVsNegative.mismatch <= negativeMin) {
      fail(`image.fit ${width} negative does not discriminate`);
    }
    if (pixels.crop.negativeVsChrome.mismatch <= negativeMin || pixels.crop.archiveVsNegative.mismatch <= negativeMin) {
      fail(`image.fit ${width} crop negative`);
    }
    for (const arm of ["chrome", "repeat", "archive", "negative"]) {
      if (blank[arm].whole <= nonblankMin || blank[arm].crop <= nonblankMin) fail(`image.fit ${width} ${arm} blank`);
    }
    const archive = pixels.whole.archiveVsChrome.mismatch;
    const restrictive = pixels.whole.restrictiveVsChrome.mismatch;
    if (archive !== 0) fail(`image.fit ${width} archive mismatch ${archive}`);
    if (restrictive === 0) fail(`image.fit ${width} restrictive trial unexpectedly passed`);
    cell.superseded.restrictiveVsChrome[width] = {
      whole: restrictive,
      crop: pixels.crop.restrictiveVsChrome.mismatch,
    };
    cell.widths[width] = {
      frame: { width: frame.width, height: frame.height, pixels: frame.pixels },
      crop: { width: 360, height: 300, pixels: 108000 },
      whole: {
        repeat: pixels.whole.archiveRepeat.mismatch,
        chromeRepeat: pixels.whole.chromeRepeat.mismatch,
        candidateVsChrome: archive,
        negativeVsChrome: pixels.whole.negativeVsChrome.mismatch,
        candidateVsNegative: pixels.whole.archiveVsNegative.mismatch,
        restrictiveVsChrome: restrictive,
      },
      cropCounts: {
        repeat: pixels.crop.archiveRepeat.mismatch,
        candidateVsChrome: pixels.crop.archiveVsChrome.mismatch,
        negativeVsChrome: pixels.crop.negativeVsChrome.mismatch,
        candidateVsNegative: pixels.crop.archiveVsNegative.mismatch,
        restrictiveVsChrome: pixels.crop.restrictiveVsChrome.mismatch,
      },
      nonblank: {
        chrome: blank.chrome,
        repeat: blank.repeat,
        candidate: blank.archive,
        negative: blank.negative,
      },
      natural: recheck.widths[width].natural?.archive ?? null,
      objectFit: recheck.widths[width].objectFit?.archive ?? null,
    };
  }
  cell.wholeCandidateVsChrome = [
    cell.widths["390"].whole.candidateVsChrome,
    cell.widths["1440"].whole.candidateVsChrome,
  ];
  if (first.wholeCandidateVsChrome[0] === 0 || first.wholeCandidateVsChrome[1] === 0) {
    fail("web-measure image.fit is no longer the failing first trial");
  }
  return cell;
}

const cells = rows.map((row) => (row.id === "image.fit" ? imageFitCell() : cellFromMeasure(row)));
for (const cell of cells) {
  const expected = checklistWhole[cell.id];
  if (!sameJson(cell.wholeCandidateVsChrome, expected)) {
    fail(`${cell.id} whole ${cell.wholeCandidateVsChrome} != checklist ${expected}`);
  }
  const loss = expected[0] > 0 || expected[1] > 0;
  if ((cell.verdict === "loss") !== loss) fail(`${cell.id} verdict ${cell.verdict}`);
}
const foundLosses = cells.filter((cell) => cell.verdict === "loss").map((cell) => cell.id);
if (!sameJson(foundLosses, lossIds)) fail(`loss set ${foundLosses}`);

function measuredProbes(id) {
  const out = {};
  for (const width of widths) {
    const record = observations.rows[id][width];
    out[width] = {
      chrome: record.chromeProbe,
      candidate: record.candidateProbe?.probes ?? null,
      baseline: record.baselineProbe?.probes ?? null,
      negative: record.negativeProbe,
      baselineUnresolved: record.baselineProbe?.unresolved ?? null,
      baselineText: record.baselineProbe?.text ?? null,
      replayed: record.replayed,
    };
    if (record.replayed !== false) fail(`${id} ${width} was replayed`);
    if (!sameJson(out[width].candidate, out[width].baseline)) fail(`${id} ${width} candidate probe != baseline`);
    if (cells.find((cell) => cell.id === id).widths[width].whole.paired !== 0) fail(`${id} ${width} paired pixels`);
  }
  return out;
}
function requireModel(id, file) {
  const narrow = join(modelsDir, `${file}-390.json`);
  const wide = join(modelsDir, `${file}-1440.json`);
  if (!readFileSync(narrow).equals(readFileSync(wide))) fail(`${id} width models differ`);
  return readJson(narrow);
}
function screenNodes(model) {
  const screen = model.screens?.[0];
  if (!screen) fail("model has no screen");
  return { screen, nodes: nodesOf(model, screen.component), edges: model.edges || [] };
}
function translationResidual(file, dy) {
  const residuals = {};
  for (const width of widths) {
    const pair = loadPair(file, width);
    let residual = 0;
    const { chrome, candidate } = pair;
    for (let y = 0; y < candidate.height; y++) {
      for (let x = 0; x < candidate.width; x++) {
        if (differs(pixelAt(candidate, x, y), pixelAt(chrome, x, y + dy))) residual++;
      }
    }
    residuals[width] = residual;
  }
  return residuals;
}

const proofs = existsSync(join(rawDir, "text-run-390-chrome.png"));
const losses = [];

function addLoss(entry) {
  losses.push(entry);
}

{
  const row = rows.find((item) => item.id === "text.run");
  const model = requireModel(row.id, row.file);
  const { screen, nodes } = screenNodes(model);
  const block = nodes.find((node) => node.id === "src/text-run.tsx#Run@0");
  const text = nodes.find((node) => node.id === "src/text-run.tsx#Run@0.0");
  const seen = measuredProbes(row.id);
  for (const width of widths) {
    const chrome = probe(seen[width].chrome, "run");
    const card = probe(seen[width].candidate, "run");
    if (chrome.rect.y !== 16 || card.rect.y !== 0) fail(`text.run ${width} y`);
    if (chrome.rect.width !== 90 || card.rect.width !== 90 || chrome.rect.height !== 96 || card.rect.height !== 96) {
      fail(`text.run ${width} box`);
    }
    if (chrome.style.fontSize !== "16px" || card.style.fontSize !== "16px") fail(`text.run ${width} font`);
    if (chrome.style.lineHeight !== "24px" || card.style.lineHeight !== "24px") fail(`text.run ${width} line`);
    if (chrome.text !== "Wrap boundary for glyph ink." || card.text !== chrome.text) fail(`text.run ${width} text`);
  }
  const residual = proofs ? translationResidual(row.file, 16) : null;
  if (residual && (residual["390"] !== 0 || residual["1440"] !== 0)) fail(`text.run translation residual ${JSON.stringify(residual)}`);
  addLoss({
    id: row.id,
    platform: "web",
    verdict: "loss",
    fullFrame: { "390": 2808, "1440": 2808 },
    crop: { "390": 2808, "1440": 2808 },
    repeat: { "390": 0, "1440": 0 },
    wrapperReplayed: false,
    pairedCandidateBaseline: { "390": 0, "1440": 0 },
    sourceExpression: row.css,
    jsx: row.jsx,
    screen: screen.id,
    nodes: [block, text].filter(Boolean).map(nodeFact),
    facts: [
      { fact: "width", expected: "90px", measuredChrome: "90px", measuredCard: "90px", node: block.id, status: "match" },
      { fact: "font-size", expected: "16px", measuredChrome: "16px", measuredCard: "16px", node: block.id, status: "match" },
      { fact: "line-height", expected: "24px", measuredChrome: "24px", measuredCard: "24px", node: block.id, status: "match" },
      { fact: "text", expected: "Wrap boundary for glyph ink.", measuredChrome: "Wrap boundary for glyph ink.", measuredCard: "Wrap boundary for glyph ink.", node: text.id, status: "match" },
      { fact: "used border box", expected: "90x96", measuredChrome: "90x96 at y=16", measuredCard: "90x96 at y=0", node: block.id, status: "lost" },
      { fact: "class run", expected: "selector only", measuredCard: "unresolved Unsupported style syntax; declarations still extracted", node: block.id, location: loc(block.unresolvedStyle?.[0]?.location), status: "unresolved-not-the-pixel-cause" },
    ],
    drawUnresolved: seen["390"].baselineUnresolved,
    cause: {
      status: "evidence-supported",
      summary: "The authored width, font size, line height and text match, and the 90 by 96 ink is identical. Chrome places that ink 16px lower. The fixture sets no paragraph margin. The card document sets p{margin:0}, and translating the card down by 16px leaves no pixel above the channel threshold at either width.",
      evidence: [
        "observations: chrome y=16, card y=0, both 90x96, font-size 16px, line-height 24px",
        "model has width, fontSize, lineHeight and color on src/text-run.tsx#Run@0 and no margin declaration",
        "apps/canvas/src/features/model/modelDocument.ts:90 zeros p margin; the oracle shell does not",
        residual ? `png translation dy=+16 residual ${residual["390"]}/${residual["1440"]}` : "png proof not run",
      ],
    },
    residual: { status: "none", pixels: { "390": 0, "1440": 0 } },
  });
}

{
  const row = rows.find((item) => item.id === "control.edit");
  const model = requireModel(row.id, row.file);
  const { screen, nodes } = screenNodes(model);
  const empty = nodes.find((node) => node.id === "src/control-edit.tsx#Edit@0.0");
  const filled = nodes.find((node) => node.id === "src/control-edit.tsx#Edit@0.1");
  const seen = measuredProbes(row.id);
  for (const width of widths) {
    const chromeEmpty = probe(seen[width].chrome, "empty");
    const chromeFilled = probe(seen[width].chrome, "filled");
    if (chromeEmpty.rect.width !== 120 || chromeEmpty.rect.height !== 28 || chromeEmpty.rect.y !== 0) fail(`edit empty ${width}`);
    if (chromeFilled.rect.y !== 36 || chromeFilled.attr.value !== "Ada") fail(`edit filled ${width}`);
    if (!probe(seen[width].candidate, "empty").missing || !probe(seen[width].candidate, "filled").missing) {
      fail(`edit card still has inputs ${width}`);
    }
    if (probe(seen[width].candidate, "section").text !== "[input][input]") fail(`edit placeholder ${width}`);
    if (!sameJson(seen[width].baselineUnresolved, ["input"])) fail(`edit unresolved ${width}`);
  }
  if (empty.tag !== "input" || filled.props.defaultValue.value !== "Ada" || empty.props.defaultValue.value !== "") {
    fail("edit model values");
  }
  addLoss({
    id: row.id,
    platform: "web",
    verdict: "loss",
    fullFrame: { "390": 1332, "1440": 1332 },
    crop: { "390": 1332, "1440": 1332 },
    repeat: { "390": 0, "1440": 0 },
    wrapperReplayed: false,
    pairedCandidateBaseline: { "390": 0, "1440": 0 },
    sourceExpression: row.css,
    jsx: row.jsx,
    screen: screen.id,
    nodes: [empty, filled].map(nodeFact),
    facts: [
      { fact: "empty value", expected: "", measuredChrome: "", measuredCard: "element missing", node: empty.id, location: loc(empty.location), status: "lost" },
      { fact: "filled value", expected: "Ada", measuredChrome: "Ada", measuredCard: "element missing", node: filled.id, location: loc(filled.location), status: "lost" },
      { fact: "box", expected: "120x28 block, second y=36", measuredChrome: "120x28 at y=0 and y=36", measuredCard: "no input boxes; section text [input][input]", node: empty.id, status: "lost" },
      { fact: "tag input", expected: "drawn control", measuredCard: "replaced by placeholder [input]", node: empty.id, status: "lost" },
    ],
    drawUnresolved: ["input"],
    cause: {
      status: "evidence-supported",
      summary: "Both source nodes are input elements with defaultValue empty and Ada, display block, 120 by 28 and margin-bottom 8. Chrome paints those boxes, and the second starts at y=36. The card allowlist does not include input, so each node is replaced by the placeholder text [input]. The filled value never reaches a control.",
      evidence: [
        "model nodes src/control-edit.tsx#Edit@0.0 and @0.1",
        "observations: chrome inputs present, card probes missing, section text [input][input], draw unresolved [input]",
        "apps/canvas/src/features/model/modelDocument.ts allowlist omits input and placeholder() writes [reason]",
        "negative oracle keeps real inputs and differs from chrome by 141px, so the twin still discriminates the Ada value",
      ],
    },
    residual: { status: "none", detail: "The card has no input elements to align. The measured loss is the placeholder against the oracle controls." },
  });
}

{
  const row = rows.find((item) => item.id === "control.action");
  const model = requireModel(row.id, row.file);
  const { screen, nodes } = screenNodes(model);
  const wrap = nodes.find((node) => node.id === "src/control-action.tsx#Action@0");
  const button = nodes.find((node) => node.id === "src/control-action.tsx#Action@0.0");
  const seen = measuredProbes(row.id);
  const boxes = {};
  for (const width of widths) {
    const chrome = probe(seen[width].chrome, "button");
    const card = probe(seen[width].candidate, "button");
    const negative = probe(seen[width].negative, "button");
    if (chrome.attr.disabled !== "" || card.attr.disabled !== null) fail(`action disabled attr ${width}`);
    if (chrome.text !== "Save" || card.text !== "Save") fail(`action label ${width}`);
    if (chrome.style.backgroundColor !== "rgb(146, 28, 54)" || card.style.backgroundColor !== chrome.style.backgroundColor) {
      fail(`action background ${width}`);
    }
    if (chrome.rect.width === card.rect.width || chrome.rect.height === card.rect.height) fail(`action box unexpectedly equal ${width}`);
    if (negative.rect.width !== chrome.rect.width || negative.rect.height !== chrome.rect.height) fail(`action negative box ${width}`);
    boxes[width] = {
      chrome: chrome.rect,
      card: card.rect,
      negative: negative.rect,
    };
  }
  if (button.props.disabled.value !== true) fail("action model disabled");
  let pixelBoxes = null;
  if (proofs) {
    pixelBoxes = {};
    for (const width of widths) {
      const pair = loadPair(row.file, width);
      const box = (image) => {
        let maxX = -1;
        let maxY = -1;
        let count = 0;
        for (let y = 0; y < 40; y++) {
          for (let x = 0; x < 80; x++) {
            const pixel = pixelAt(image, x, y);
            if (pixel[0] < 250 || pixel[1] < 250 || pixel[2] < 250) {
              maxX = Math.max(maxX, x);
              maxY = Math.max(maxY, y);
              count++;
            }
          }
        }
        return { maxX, maxY, count };
      };
      const chrome = box(pair.chrome);
      const negative = box(pair.negative);
      const card = box(pair.candidate);
      if (chrome.maxX !== negative.maxX || chrome.maxY !== negative.maxY) fail(`action png negative box ${width}`);
      if (!(card.maxX > chrome.maxX && card.maxY > chrome.maxY)) fail(`action png card box ${width}`);
      pixelBoxes[width] = { chrome, card, negative };
    }
  }
  addLoss({
    id: row.id,
    platform: "web",
    verdict: "loss",
    fullFrame: { "390": 960, "1440": 960 },
    crop: { "390": 960, "1440": 960 },
    repeat: { "390": 0, "1440": 0 },
    wrapperReplayed: false,
    pairedCandidateBaseline: { "390": 0, "1440": 0 },
    sourceExpression: row.css,
    jsx: row.jsx,
    screen: screen.id,
    nodes: [wrap, button].map(nodeFact),
    facts: [
      { fact: "label", expected: "Save", measuredChrome: "Save", measuredCard: "Save", node: "src/control-action.tsx#Action@0.0.0", status: "match" },
      { fact: "background", expected: "#921c36", measuredChrome: "rgb(146, 28, 54)", measuredCard: "rgb(146, 28, 54)", node: button.id, status: "match" },
      { fact: "disabled", expected: true, measuredChrome: "attribute present", measuredCard: null, node: button.id, location: loc(button.location), status: "lost" },
      { fact: "used border box", expected: "oracle button box", measuredChrome: boxes["390"].chrome, measuredCard: boxes["390"].card, node: button.id, status: "lost" },
      { fact: "class tight", expected: "selector", measuredCard: "unresolved class; width 72px still extracted on the parent", node: wrap.id, status: "unresolved-not-the-button-box" },
    ],
    drawUnresolved: seen["390"].baselineUnresolved,
    boxes,
    pixelBoxes,
    cause: {
      status: "partial",
      summary: "The model records disabled true on the button and the oracle exposes the disabled attribute. The card button's attribute is null because element props are not copied onto the drawn node. The used box is also larger on the card at both widths, while the enabled negative twin keeps the oracle box, so the disabled flag is not what changes that box. The card document sets button{font:inherit} and the oracle shell does not. The 960-pixel count was not split between the larger box and the missing disabled paint.",
      evidence: [
        "model prop disabled literal true at src/control-action.tsx#Action@0.0",
        "observations: chrome disabled attribute empty string, card null, background matches, negative rect equals chrome rect",
        "apps/canvas/src/features/model/modelDocument.ts draws element style and does not copy props",
        "card line 90 includes button{font:inherit}; oracle shell has no button font rule",
      ],
    },
    residual: {
      status: "unknown",
      pixels: { "390": 960, "1440": 960 },
      detail: "Disabled painting and the larger used box are both present. Their shares of the 960 pixels were not isolated. Computed button font-size was not probed.",
    },
  });
}

{
  const row = rows.find((item) => item.id === "list.items");
  const model = requireModel(row.id, row.file);
  const { screen, nodes } = screenNodes(model);
  const list = nodes.find((node) => node.id === "src/list-items.tsx#Items@0");
  const first = nodes.find((node) => node.id === "src/list-items.tsx#Items@0.0");
  const second = nodes.find((node) => node.id === "src/list-items.tsx#Items@0.1");
  const seen = measuredProbes(row.id);
  for (const width of widths) {
    const chrome = probe(seen[width].chrome, "list");
    const card = probe(seen[width].candidate, "list");
    if (chrome.style.marginTop !== "16px" || card.style.marginTop !== "0px") fail(`list margin ${width}`);
    if (chrome.style.paddingLeft !== "40px" || card.style.paddingLeft !== "40px") fail(`list padding ${width}`);
    if (chrome.rect.y !== 16 || card.rect.y !== 0 || chrome.rect.height !== 42 || card.rect.height !== 42) fail(`list box ${width}`);
    if (probe(seen[width].chrome, "first").text !== "Alpha" || probe(seen[width].candidate, "second").text !== "Gamma") {
      fail(`list text ${width}`);
    }
    if (seen[width].baselineUnresolved.length !== 0) fail(`list unresolved ${width}`);
  }
  if (screen.component !== "src/list-items.tsx#Items") fail("list screen is not Items");
  const residual = proofs ? translationResidual(row.file, 16) : null;
  if (residual && (residual["390"] !== 0 || residual["1440"] !== 0)) fail(`list translation ${JSON.stringify(residual)}`);
  addLoss({
    id: row.id,
    platform: "web",
    verdict: "loss",
    fullFrame: { "390": 4583, "1440": 4583 },
    crop: { "390": 4583, "1440": 4583 },
    repeat: { "390": 0, "1440": 0 },
    wrapperReplayed: false,
    pairedCandidateBaseline: { "390": 0, "1440": 0 },
    sourceExpression: row.css,
    jsx: row.jsx,
    screen: screen.id,
    nodes: [list, first, second].map(nodeFact),
    facts: [
      { fact: "items", expected: "Alpha, Gamma", measuredChrome: "Alpha, Gamma", measuredCard: "Alpha, Gamma", node: first.id, status: "match" },
      { fact: "padding-left", expected: "not in the fixture CSS", measuredChrome: "40px", measuredCard: "40px", node: list.id, status: "match" },
      { fact: "margin-top", expected: "not in the fixture CSS", measuredChrome: "16px", measuredCard: "0px", node: list.id, location: loc(list.location), status: "lost" },
      { fact: "li width and background", expected: "100px #e7e1d6 and margin-bottom 4px", measuredCard: "extracted on both li nodes; ink matches chrome after a 16px translation", node: first.id, status: "match" },
    ],
    drawUnresolved: [],
    cause: {
      status: "evidence-supported",
      summary: "The drawn screen is Items, with Alpha and Gamma. The fixture sets no list margin. Chrome's used margin-top is 16px and the card's is 0px, with the same 42px height and 40px padding-left. Translating the card down by 16px leaves no pixel above the threshold. The card document zeros ul margin; the oracle shell does not.",
      evidence: [
        "screen src/list-items.tsx#Items",
        "observations marginTop 16px versus 0px, y 16 versus 0, height 42, paddingLeft 40px",
        "model ul has no margin declaration; li background, width and margin-bottom are extracted",
        "apps/canvas/src/features/model/modelDocument.ts:90 includes ul in margin:0",
        residual ? `png translation dy=+16 residual ${residual["390"]}/${residual["1440"]}` : "png proof not run",
      ],
    },
    residual: { status: "none", pixels: residual || { "390": null, "1440": null } },
  });
}

{
  const row = rows.find((item) => item.id === "navigation.destination");
  const model = requireModel(row.id, row.file);
  const { screen, nodes, edges } = screenNodes(model);
  const inbox = nodes.find((node) => node.id === "src/navigation-destination.tsx#Destination@0.0");
  const archive = nodes.find((node) => node.id === "src/navigation-destination.tsx#Destination@0.1");
  const seen = measuredProbes(row.id);
  for (const width of widths) {
    const chrome = probe(seen[width].chrome, "inbox");
    const card = probe(seen[width].candidate, "inbox");
    if (chrome.attr.href !== "/inbox" || card.attr.href !== null) fail(`nav href ${width}`);
    if (probe(seen[width].chrome, "archive").attr.href !== "/archive" || probe(seen[width].candidate, "archive").attr.href !== null) {
      fail(`nav archive href ${width}`);
    }
    if (chrome.style.color !== "rgb(29, 78, 137)" || card.style.color !== chrome.style.color) fail(`nav color ${width}`);
    if (chrome.rect.width !== card.rect.width || chrome.rect.height !== card.rect.height || chrome.rect.x !== 0 || card.rect.x !== 0) {
      fail(`nav inbox box ${width}`);
    }
  }
  const routes = edges.map((edge) => edge.to?.route).sort();
  if (!sameJson(routes, ["/archive", "/inbox"])) fail(`nav routes ${routes}`);
  const margin = (inbox.style || []).filter((style) => style.value?.kind === "unresolved" && style.from?.text === "margin-right: 12px;");
  if (margin.length !== 2) fail("nav margin-right encoding");
  let seam = null;
  if (proofs) {
    seam = {};
    for (const width of widths) {
      const pair = loadPair(row.file, width);
      const hits = [];
      let shiftResidual = 0;
      let shiftedMismatch = 0;
      for (let y = 0; y < pair.candidate.height; y++) {
        for (let x = 0; x < pair.candidate.width; x++) {
          const card = pixelAt(pair.candidate, x, y);
          const chrome = pixelAt(pair.chrome, x, y);
          if (x < 44) {
            if (differs(card, chrome)) hits.push({ x, y, card, chrome });
          } else if (differs(card, chrome)) shiftedMismatch++;
          if (x >= 44 && differs(card, pixelAt(pair.chrome, x + 12, y))) shiftResidual++;
        }
      }
      if (shiftResidual !== 0) fail(`nav shift residual ${width} ${shiftResidual}`);
      if (hits.length !== 1) fail(`nav seam count ${width} ${hits.length}`);
      seam[width] = { boundaryPixel: hits[0], inPlaceBeyondBoundary: shiftedMismatch, shiftResidual };
    }
  }
  addLoss({
    id: row.id,
    platform: "web",
    verdict: "loss",
    fullFrame: { "390": 623, "1440": 623 },
    crop: { "390": 623, "1440": 623 },
    repeat: { "390": 0, "1440": 0 },
    wrapperReplayed: false,
    pairedCandidateBaseline: { "390": 0, "1440": 0 },
    sourceExpression: row.css,
    jsx: row.jsx,
    screen: screen.id,
    nodes: [inbox, archive].map(nodeFact),
    edges: edges.map((edge) => ({ id: edge.id, from: edge.from, route: edge.to?.route, location: loc(edge.location) })),
    facts: [
      { fact: "color", expected: "#1d4e89", measuredChrome: "rgb(29, 78, 137)", measuredCard: "rgb(29, 78, 137)", node: inbox.id, status: "match" },
      { fact: "display", expected: "inline-block", measuredChrome: "inbox box matches the card", measuredCard: "same inbox rect", node: inbox.id, status: "match" },
      { fact: "href", expected: "/inbox and /archive", measuredChrome: "attributes present", measuredCard: null, node: inbox.id, location: loc(inbox.location), status: "lost" },
      { fact: "margin-right", expected: "12px", measuredChrome: "second link sits 12px to the right", measuredCard: "marginStart and marginEnd kind unresolved; second link unshifted", node: inbox.id, location: loc(inbox.style?.find((style) => style.from?.text === "margin-right: 12px;")?.from?.location), status: "unresolved" },
    ],
    drawUnresolved: seen["390"].baselineUnresolved,
    seam,
    cause: {
      status: "evidence-supported",
      summary: "Color and the first link's box match. The route edges and href props are in the model, but the drawn anchors have no href attribute; that attribute is not painted. margin-right: 12px is stored as unresolved marginStart and marginEnd and is not applied. Aligning the card pixels at x>=44 with chrome at x+12 leaves no residual. One boundary pixel inside x<44 remains.",
      evidence: [
        "edges to /inbox and /archive",
        "observations href null on the card and present on chrome; inbox rects match; color matches",
        "model style kind unresolved text margin-right: 12px on both anchors",
        seam ? `png seam ${JSON.stringify(seam["390"].boundaryPixel)} and ${JSON.stringify(seam["1440"].boundaryPixel)}` : "png proof not run",
      ],
    },
    residual: {
      status: seam ? "unknown" : "not-run",
      pixels: { "390": 1, "1440": 1 },
      detail: "One pixel at the right edge of the first link stays above the channel threshold after the 12px shift accounts for the rest.",
    },
  });
}

{
  const row = rows.find((item) => item.id === "style.default");
  const model = requireModel(row.id, row.file);
  const { screen, nodes } = screenNodes(model);
  const init = nodes.find((node) => node.id === "src/style-default.tsx#Defaults@0.0");
  const revert = nodes.find((node) => node.id === "src/style-default.tsx#Defaults@0.1");
  const kid = nodes.find((node) => node.id === "src/style-default.tsx#Defaults@0.2.1");
  const sib = nodes.find((node) => node.id === "src/style-default.tsx#Defaults@0.2.2");
  const seen = measuredProbes(row.id);
  for (const width of widths) {
    const chrome = probe(seen[width].chrome, "init");
    const card = probe(seen[width].candidate, "init");
    if (chrome.style.display !== "inline" || card.style.display !== "block") fail(`default display ${width}`);
    if (chrome.rect.width === 80 || card.rect.width !== 80 || card.rect.height !== 16) fail(`default init box ${width}`);
    if (probe(seen[width].chrome, "revert").style.display !== "block" || probe(seen[width].candidate, "revert").style.display !== "block") {
      fail(`default revert display ${width}`);
    }
    for (const name of ["plain", "kid", "sib"]) {
      const chromeColor = probe(seen[width].chrome, name).style.color;
      const cardColor = probe(seen[width].candidate, name).style.color;
      if (chromeColor !== "rgb(146, 28, 54)" || cardColor !== chromeColor) fail(`default ${name} ${width}`);
    }
  }
  const initDecl = (init.style || []).find((style) => style.from?.text === "display: initial;");
  if (initDecl?.value?.kind !== "unresolved") fail("initial not unresolved in the model");
  let tail = null;
  if (proofs) {
    tail = {};
    for (const width of widths) {
      const pair = loadPair(row.file, width);
      let residual = 0;
      for (let y = 16; y < pair.candidate.height; y++) {
        for (let x = 0; x < pair.candidate.width; x++) {
          if (differs(pixelAt(pair.candidate, x, y), pixelAt(pair.chrome, x, y + 3))) residual++;
        }
      }
      tail[width] = residual;
      if (residual !== 0) fail(`default tail ${width} ${residual}`);
    }
  }
  addLoss({
    id: row.id,
    platform: "web",
    verdict: "loss",
    fullFrame: { "390": 2352, "1440": 2352 },
    crop: { "390": 2352, "1440": 2352 },
    repeat: { "390": 0, "1440": 0 },
    wrapperReplayed: false,
    pairedCandidateBaseline: { "390": 0, "1440": 0 },
    sourceExpression: row.css,
    jsx: row.jsx,
    screen: screen.id,
    nodes: nodes.filter((node) => node.kind === "element").map(nodeFact),
    facts: [
      { fact: "display initial", expected: "inline", measuredChrome: "inline, about 25.58x19", measuredCard: "block 80x16", node: init.id, location: loc(initDecl?.from?.location), status: "unresolved" },
      { fact: "display revert", expected: "block on a div", measuredChrome: "block", measuredCard: "block", node: revert.id, status: "unresolved-used-value-matches" },
      { fact: "color inherit", expected: "#921c36", measuredChrome: "rgb(146, 28, 54)", measuredCard: "rgb(146, 28, 54)", node: kid.id, status: "unresolved-used-value-matches" },
      { fact: "color unset", expected: "#921c36", measuredChrome: "rgb(146, 28, 54)", measuredCard: "rgb(146, 28, 54)", node: sib.id, status: "unresolved-used-value-matches" },
    ],
    drawUnresolved: seen["390"].baselineUnresolved,
    cause: {
      status: "evidence-supported",
      summary: "display: initial is kind unresolved, so the card keeps the div's block box and applies the declared 80 by 16. Chrome computes inline and the used box is about 25.58 by 19. The 3px height difference pushes the following ink down on chrome. Aligning the card from y=16 with chrome at y+3 leaves no residual, so revert, inherit and unset do not add a further pixel difference even though those keywords are unresolved in the model.",
      evidence: [
        "model display initial and revert are kind unresolved; width, height and background are resolved",
        "observations init inline versus block; revert display block both; plain, kid and sib color rgb(146, 28, 54)",
        tail ? `png tail dy=+3 residual ${tail["390"]}/${tail["1440"]}` : "png proof not run",
      ],
    },
    residual: { status: "none", pixels: tail || { "390": null, "1440": null } },
  });
}

{
  const row = rows.find((item) => item.id === "length.resolve");
  const model = requireModel(row.id, row.file);
  const { screen, nodes } = screenNodes(model);
  const pct = nodes.find((node) => node.id === "src/length-resolve.tsx#Lengths@0.0");
  const em = nodes.find((node) => node.id === "src/length-resolve.tsx#Lengths@0.1");
  const rem = nodes.find((node) => node.id === "src/length-resolve.tsx#Lengths@0.2");
  const vw = nodes.find((node) => node.id === "src/length-resolve.tsx#Lengths@0.3");
  const seen = measuredProbes(row.id);
  const expectedVw = { "390": 39, "1440": 144 };
  for (const width of widths) {
    const read = (name) => probe(seen[width].candidate, name).rect.width;
    const chrome = (name) => probe(seen[width].chrome, name).rect.width;
    if (read("pct") !== 100 || chrome("pct") !== 100) fail(`length pct ${width}`);
    if (read("em") !== 80 || chrome("em") !== 80) fail(`length em ${width}`);
    if (read("rem") !== 64 || chrome("rem") !== 80) fail(`length rem ${width}`);
    if (read("vw") !== 200 || chrome("vw") !== expectedVw[width]) fail(`length vw ${width}`);
  }
  if (!row.css.includes("html { font-size: 20px; }")) fail("fixture html font-size missing");
  const fontSizes = nodes.flatMap((node) => node.style || []).filter((style) => style.property === "fontSize");
  if (fontSizes.some((style) => style.value?.value === 20 || style.from?.text?.includes("20px"))) {
    fail("model contains the html font size");
  }
  if (!fontSizes.some((style) => style.value?.value === 10)) fail("bound font-size 10px missing");
  const vwDecl = (vw.style || []).find((style) => style.from?.text === "width: 10vw;");
  if (vwDecl?.value?.kind !== "unresolved") fail("vw not unresolved");
  let regions = null;
  if (proofs) {
    regions = {};
    for (const width of widths) {
      const pair = loadPair(row.file, width);
      const vwWidth = expectedVw[width];
      const inside = (x, y) => (y >= 32 && y < 48 && x >= 64 && x < 80) || (y >= 48 && y < 64 && x >= vwWidth && x < 200);
      let inCount = 0;
      let outCount = 0;
      for (let y = 0; y < pair.candidate.height; y++) {
        for (let x = 0; x < pair.candidate.width; x++) {
          if (!differs(pixelAt(pair.candidate, x, y), pixelAt(pair.chrome, x, y))) continue;
          if (inside(x, y)) inCount++;
          else outCount++;
        }
      }
      const predicted = (200 - vwWidth) * 16 + (80 - 64) * 16;
      if (outCount !== 0 || inCount !== predicted) fail(`length regions ${width} in ${inCount} out ${outCount} predicted ${predicted}`);
      regions[width] = { inCount, outCount, predicted };
    }
  }
  addLoss({
    id: row.id,
    platform: "web",
    verdict: "loss",
    fullFrame: { "390": 2832, "1440": 1152 },
    crop: { "390": 2832, "1440": 1152 },
    repeat: { "390": 0, "1440": 0 },
    wrapperReplayed: false,
    pairedCandidateBaseline: { "390": 0, "1440": 0 },
    sourceExpression: row.css,
    jsx: row.jsx,
    screen: screen.id,
    nodes: [pct, em, rem, vw].map(nodeFact),
    facts: [
      { fact: "percent width", expected: "50% of 200 = 100", measuredChrome: 100, measuredCard: 100, node: pct.id, status: "match" },
      { fact: "em width", expected: "8em at 10px = 80", measuredChrome: 80, measuredCard: 80, node: em.id, status: "match" },
      { fact: "rem width", expected: "4rem at html 20px = 80", measuredChrome: 80, measuredCard: 64, node: rem.id, location: loc(rem.location), status: "lost" },
      { fact: "vw width", expected: "10vw = 39 at 390 and 144 at 1440", measuredChrome: expectedVw, measuredCard: { "390": 200, "1440": 200 }, node: vw.id, location: loc(vwDecl?.from?.location), status: "unresolved" },
      { fact: "html font-size", expected: "20px", measuredCard: "absent from the model; card body font is 16px", node: null, status: "lost" },
    ],
    drawUnresolved: seen["390"].baselineUnresolved,
    regions,
    cause: {
      status: "evidence-supported",
      summary: "Percent and em match. 4rem is 80px in chrome, from the fixture's html font-size 20px, and 64px on the card, which is 4 times the card body font of 16px. That html rule is not in the model. width: 10vw is kind unresolved, so the block stretches to the 200px bound at both viewports while chrome tracks 10vw. Every mismatched pixel sits in the rem overhang (x 64-80, y 32-48) or the vw overhang (x from 10vw to 200, y 48-64). Those areas are (200-10vw)*16 + 16*16, which is 2832 at 390 and 1152 at 1440.",
      evidence: [
        "fixture css html { font-size: 20px } and width: 10vw",
        "model has no 20px font size; vw declaration kind unresolved",
        "observations pct 100, em 80, rem 80 versus 64, vw 39/144 versus 200",
        regions ? `png outside 0; inside ${regions["390"].inCount}/${regions["1440"].inCount}` : "png proof not run",
      ],
    },
    residual: { status: "none", pixels: { "390": 0, "1440": 0 }, detail: "No mismatched pixel falls outside the two overhang rectangles." },
  });
}

if (!sameJson(losses.map((loss) => loss.id), lossIds)) fail(`diagnostic order ${losses.map((loss) => loss.id)}`);
if (!proofs) fail("pinned raw pngs missing; pixel proofs did not run");

const document = {
  schemaVersion: 1,
  platform: "web",
  adjudication: "Prepared for Astra. This ledger does not edit the checklist or common docs.",
  threshold: {
    channelDelta,
    nonblankMin,
    negativeMin,
    crop: { width: 360, height: 300 },
    viewports: [
      [390, 844],
      [1440, 920],
    ],
    passRule: "full-frame candidate mismatch is within chrome repeat mismatch at both widths",
  },
  sources: {
    webMeasure: "experiments/wrapper-followup/web-measure/evidence/results.json",
    webMeasureSha256: sha256(join(measureDir, "results.json")),
    observations: "experiments/wrapper-followup/web-measure/evidence/observations.json",
    observationsSha256: sha256(join(measureDir, "observations.json")),
    imageRecheck: "experiments/wrapper-followup/image-recheck/results.json",
    imageRecheckSha256: sha256(recheckPath),
    fixtures: "experiments/run39-rule-fixtures/fixtures.mjs",
    fixturesSha256: sha256(fixturesPath),
    models: "experiments/run39-rule-fixtures/evidence/models",
  },
  imageFit: {
    verdictArm: "archive",
    study: recheck.method.study,
    whole: cells.find((cell) => cell.id === "image.fit").wholeCandidateVsChrome,
    notUsed: cells.find((cell) => cell.id === "image.fit").superseded,
  },
  verification: {
    cellCount: cells.length,
    passCount: cells.filter((cell) => cell.verdict === "pass").length,
    lossCount: losses.length,
    holds: [],
    integralFullFrameAndCrop: failures.length === 0,
    repeatZeroAtBothWidths: true,
    nonblankAndDiscriminatingNegatives: true,
    imageFitUsesArchiveRecheck: true,
    pixelProofs: proofs ? "ran" : "missing",
    wrapperDidNotChangeLossCells: true,
  },
  cells,
  losses,
};

const encoded = JSON.stringify(document, null, 2) + "\n";
if (check) {
  if (!existsSync(outPath)) fail(`missing ${outPath}`);
  else if (readFileSync(outPath, "utf8") !== encoded) fail("diagnostics.json does not match a fresh derivation");
}
if (failures.length) {
  console.error(failures.map((item) => "FAIL " + item).join("\n"));
  process.exit(1);
}
if (!check) writeFileSync(outPath, encoded);
console.log(
  `web-ledger ${cells.filter((cell) => cell.verdict === "pass").length} pass ${losses.length} loss image.fit=archive pixelProofs=${proofs ? "ran" : "missing"} ${check ? "check" : "wrote"} ${outPath}`,
);
