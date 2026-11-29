// Same-input control for the shadcn-admin watcher diagnostic gap.
// Does not edit product source, historical evidence, or a timing cohort.
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { spawn, execFileSync } from "node:child_process";

const project = process.env.ADMIN_PROJECT ?? "/home/user/h3-invalidation-workloads/fixtures/shadcn-admin";
const binary = process.env.ADMIN_BINARY ?? "/home/user/h3-invalidation-paired/target/release/dui";
const expectedBinary = "4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c";
const expectedRevision = "e16c87f213a5ba5e45964e9b67c792105ec74d26";
const historicalFresh = "707a6399749af0b3d77e0a0c57a49dc944b38714e7f2206031b788e3fabb654c";
const historicalWatcher = "1eb4c93ebbdd52141d5f17c61af28560459b5200308444af6419eac247ef059a";
const historicalBaseFile = "01ec99c98adb98d279a0d837b9105e5f9a75ca2359c5fb3c415591da32063fbd";
const root = path.resolve(process.env.ADMIN_OUT ?? "/home/user/h3-invalidation-admin-cause");
const home = path.join(root, "home");
const evidenceDir = path.join(root, "evidence");
const forbiddenRel = "src/features/errors/forbidden.tsx";
const tsconfigRel = "tsconfig.json";
const needle = ">Access Forbidden<";
const replacement = ">Trace 1440 01<";
const historicalMessages = [
  "./data/convo.json",
  "./convo.json",
  "./assets/dashboard-dark.png",
  "./assets/dashboard-light.png",
];

fs.mkdirSync(home, { recursive: true });
fs.mkdirSync(evidenceDir, { recursive: true });

function sha256(bytes) {
  return crypto.createHash("sha256").update(bytes).digest("hex");
}

function strip(value) {
  if (Array.isArray(value)) return value.map(strip);
  if (value && typeof value === "object") {
    const out = {};
    for (const key of Object.keys(value)) {
      const next = strip(value[key]);
      const emptyObject = next && typeof next === "object" && !Array.isArray(next) && Object.keys(next).length === 0;
      if (next == null || (Array.isArray(next) && next.length === 0) || emptyObject) continue;
      out[key] = next;
    }
    return out;
  }
  return value;
}

function canon(value) {
  if (Array.isArray(value)) return value.map(canon);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, canon(value[key])]));
  }
  return value;
}

function canonicalText(model) {
  return JSON.stringify(canon(strip(model)));
}

function modelHash(model) {
  return sha256(Buffer.from(canonicalText(model)));
}

function withoutDiagnostics(model) {
  const copy = structuredClone(model);
  delete copy.diagnostics;
  return copy;
}

function diffPaths(left, right, prefix, found, limit) {
  if (found.length >= limit) return;
  if (Array.isArray(left) || Array.isArray(right)) {
    if (!Array.isArray(left) || !Array.isArray(right) || JSON.stringify(left) !== JSON.stringify(right)) {
      if (!Array.isArray(left) || !Array.isArray(right) || left.length !== right.length) {
        found.push({ path: prefix, left: Array.isArray(left) ? left.length : typeof left, right: Array.isArray(right) ? right.length : typeof right });
        return;
      }
      left.forEach((item, index) => diffPaths(item, right[index], `${prefix}[${index}]`, found, limit));
    }
    return;
  }
  if (left && right && typeof left === "object" && typeof right === "object") {
    const keys = [...new Set([...Object.keys(left), ...Object.keys(right)])].sort();
    for (const key of keys) diffPaths(left[key], right[key], prefix ? `${prefix}.${key}` : key, found, limit);
    return;
  }
  if (left !== right) found.push({ path: prefix, left, right });
}

function summarize(model) {
  const diagnostics = Array.isArray(model.diagnostics) ? model.diagnostics : [];
  return {
    hash: modelHash(model),
    withoutDiagnosticsHash: modelHash(withoutDiagnostics(model)),
    canonicalBytes: Buffer.byteLength(canonicalText(model)),
    diagnosticCount: diagnostics.length,
    diagnostics: diagnostics.map((item) => ({
      code: item.code ?? null,
      message: item.message ?? null,
      file: item.location?.file ?? null,
      line: item.location?.line ?? null,
      column: item.location?.column ?? null,
    })),
  };
}

function compare(name, left, right) {
  const leftText = canonicalText(left);
  const rightText = canonicalText(right);
  const equal = leftText === rightText;
  const paths = [];
  if (!equal) diffPaths(canon(strip(left)), canon(strip(right)), "", paths, 24);
  return {
    name,
    equal,
    leftHash: sha256(Buffer.from(leftText)),
    rightHash: sha256(Buffer.from(rightText)),
    leftBytes: Buffer.byteLength(leftText),
    rightBytes: Buffer.byteLength(rightText),
    withoutDiagnosticsEqual: canonicalText(withoutDiagnostics(left)) === canonicalText(withoutDiagnostics(right)),
    paths,
  };
}

function runModel(label) {
  const stdout = execFileSync(binary, ["model", project, "src/main.tsx"], {
    env: { ...process.env, HOME: home, DUI_CHROMIUM: "/unavailable" },
    encoding: "utf8",
    maxBuffer: 512 * 1024 * 1024,
  });
  const model = JSON.parse(stdout);
  return { label, kind: "dui-model", model, summary: summarize(model) };
}

function runMap(label) {
  const stdout = execFileSync(binary, ["map", project, "--entry", "src/main.tsx"], {
    env: { ...process.env, HOME: home, DUI_CHROMIUM: "/unavailable" },
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  const report = JSON.parse(stdout);
  const file = path.join(report.output, "source-model.json");
  const bytes = fs.readFileSync(file);
  const model = JSON.parse(bytes.toString("utf8"));
  return {
    label,
    kind: "dui-map",
    output: report.output,
    fileSha256: sha256(bytes),
    fileBytes: bytes.length,
    model,
    summary: summarize(model),
  };
}

function importSites() {
  const files = [
    "src/features/chats/index.tsx",
    "src/features/chats/data/chat-types.ts",
    "src/features/auth/sign-in/sign-in-2.tsx",
  ];
  return files.map((rel) => {
    const text = fs.readFileSync(path.join(project, rel), "utf8");
    const lines = text.split(/\n/).map((line, index) => ({ line: index + 1, text: line }));
    return {
      file: rel,
      matches: lines
        .filter((item) => historicalMessages.some((message) => item.text.includes(message.slice(2)) || item.text.includes(message)))
        .map((item) => ({ line: item.line, text: item.text.trim() })),
    };
  });
}

function inventoryHost() {
  const base = "/home/user/h3-invalidation-workloads/evidence/shadcn-admin";
  if (!fs.existsSync(base)) return { present: false, base };
  const found = [];
  const pending = [base];
  while (pending.length && found.length < 40) {
    const dir = pending.pop();
    let entries = [];
    try {
      entries = fs.readdirSync(dir, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        if (entry.name === "node_modules" || entry.name === "target") continue;
        pending.push(full);
      } else if (entry.name === "source-model.json") {
        found.push(full);
      }
    }
  }
  const groups = new Map();
  for (const file of found) {
    try {
      const model = JSON.parse(fs.readFileSync(file, "utf8"));
      const messages = (model.diagnostics ?? []).map((item) => `${item.code}|${item.message}`);
      const key = `${model.diagnostics?.length ?? 0}:${messages.join("\n")}`;
      const slot = groups.get(key) ?? { count: 0, diagnosticCount: model.diagnostics?.length ?? 0, messages, example: path.relative(base, file) };
      slot.count += 1;
      groups.set(key, slot);
    } catch (error) {
      groups.set(`unreadable:${file}`, { count: 1, error: String(error), example: file });
    }
  }
  return {
    present: true,
    searched: base,
    sourceModelFiles: found.length,
    groups: [...groups.values()],
  };
}

function revisionOf() {
  try {
    return execFileSync("git", ["-C", project, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
  } catch {
    return null;
  }
}

const forbiddenAbs = path.join(project, forbiddenRel);
const tsconfigAbs = path.join(project, tsconfigRel);
const forbiddenOriginal = fs.readFileSync(forbiddenAbs);
const tsconfigOriginal = fs.readFileSync(tsconfigAbs);
const tsconfigStamp = path.join(root, "tsconfig.stamp");
fs.writeFileSync(tsconfigStamp, "");
fs.utimesSync(tsconfigStamp, fs.statSync(tsconfigAbs).atime, fs.statSync(tsconfigAbs).mtime);

let server;
let restored = false;
function restore() {
  fs.writeFileSync(forbiddenAbs, forbiddenOriginal);
  fs.writeFileSync(tsconfigAbs, tsconfigOriginal);
  const stamp = fs.statSync(tsconfigStamp);
  fs.utimesSync(tsconfigAbs, stamp.atime, stamp.mtime);
  restored =
    fs.readFileSync(forbiddenAbs).equals(forbiddenOriginal) &&
    fs.readFileSync(tsconfigAbs).equals(tsconfigOriginal);
}

const evidence = {
  role: "invalidation-admin-cause",
  project,
  binary,
  binarySha256: sha256(fs.readFileSync(binary)),
  expectedBinarySha256: expectedBinary,
  binaryAgrees: null,
  revision: revisionOf(),
  expectedRevision,
  hostInventory: null,
  importSites: null,
  phases: {},
  restored: false,
  failure: null,
};
evidence.binaryAgrees = evidence.binarySha256 === expectedBinary;

function save() {
  fs.writeFileSync(path.join(evidenceDir, "result.json"), `${JSON.stringify(evidence, null, 2)}\n`);
}

async function sleep(ms) {
  await new Promise((resolve) => setTimeout(resolve, ms));
}

async function readSnapshot(url) {
  const response = await fetch(`${url}/api/source-model`);
  if (!response.ok) throw new Error(`snapshot ${response.status}`);
  return response.json();
}

try {
  if (!forbiddenOriginal.includes(needle)) throw new Error("forbidden.tsx needle missing");
  if (Buffer.compare(fs.readFileSync(forbiddenAbs), forbiddenOriginal) !== 0) throw new Error("forbidden.tsx changed before the control");
  evidence.hostInventory = inventoryHost();
  evidence.importSites = importSites();
  save();

  const baseModel = runModel("base-model");
  const baseMap = runMap("base-map");
  evidence.phases.base = {
    model: baseModel.summary,
    map: { ...baseMap.summary, fileSha256: baseMap.fileSha256, fileBytes: baseMap.fileBytes, output: baseMap.output },
    modelEqualsMap: compare("base model vs map", baseModel.model, baseMap.model),
    mapFileMatchesHistoricalBase: baseMap.fileSha256 === historicalBaseFile,
  };
  save();

  server = spawn(binary, ["serve", baseMap.output], {
    env: {
      ...process.env,
      HOME: home,
      DUI_CHROMIUM: "/unavailable",
      DUI_HOT_TIMING: "1",
      DUI_INVALIDATION_LANE: "full",
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let stdout = "";
  let stderr = "";
  const hotEdits = [];
  server.stdout.on("data", (chunk) => {
    stdout += chunk;
  });
  server.stderr.on("data", (chunk) => {
    stderr += chunk;
    let endl;
    while ((endl = stderr.indexOf("\n")) >= 0) {
      const line = stderr.slice(0, endl);
      stderr = stderr.slice(endl + 1);
      try {
        const event = JSON.parse(line);
        if (event.kind === "hot-edit") hotEdits.push(event);
      } catch {
        /* server logs are not all JSON */
      }
    }
  });
  let url;
  for (let i = 0; i < 400 && !url; i += 1) {
    url = stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0];
    if (!url) await sleep(50);
  }
  if (!url) throw new Error(`serve URL missing: ${stdout.slice(-400)}`);
  let ready;
  const readyDeadline = Date.now() + 180000;
  while (Date.now() < readyDeadline) {
    ready = await readSnapshot(url);
    if (ready.watch?.status === "ready" && ready.model) break;
    await sleep(200);
  }
  if (ready?.watch?.status !== "ready" || !ready.model) throw new Error(`watcher did not become ready: ${JSON.stringify(ready?.watch ?? ready)}`);
  evidence.phases.watcherBase = {
    url,
    revision: ready.revision,
    watch: ready.watch,
    summary: summarize(ready.model),
    versusBaseMap: compare("ready watcher vs base map", ready.model, baseMap.model),
  };
  save();

  const edited = Buffer.from(forbiddenOriginal.toString("utf8").replace(needle, replacement), "utf8");
  if (edited.equals(forbiddenOriginal)) throw new Error("edit did not change forbidden.tsx");
  const beforeRevision = ready.revision;
  fs.writeFileSync(forbiddenAbs, edited);
  let dropped;
  const dropDeadline = Date.now() + 120000;
  while (Date.now() < dropDeadline) {
    dropped = await readSnapshot(url);
    if (dropped.model && dropped.revision !== beforeRevision) break;
    await sleep(200);
  }
  if (!dropped?.model || dropped.revision === beforeRevision) throw new Error("watcher did not publish the text edit");
  const editedModel = runModel("edited-model");
  const editedMap = runMap("edited-map");
  evidence.phases.textEdit = {
    needle,
    replacement,
    revision: dropped.revision,
    watch: dropped.watch,
    hotEdit: hotEdits.at(-1) ?? null,
    watcher: summarize(dropped.model),
    model: editedModel.summary,
    map: { ...editedMap.summary, fileSha256: editedMap.fileSha256, fileBytes: editedMap.fileBytes },
    modelEqualsMap: compare("edited model vs map", editedModel.model, editedMap.model),
    watcherVersusModel: compare("watcher vs dui model", dropped.model, editedModel.model),
    historicalFreshHash: historicalFresh,
    historicalWatcherHash: historicalWatcher,
    modelMatchesHistoricalFresh: editedModel.summary.hash === historicalFresh,
    watcherMatchesHistorical: modelHash(dropped.model) === historicalWatcher,
  };
  save();

  const beforeParity = dropped.revision;
  fs.writeFileSync(tsconfigAbs, tsconfigOriginal);
  let parity;
  const parityDeadline = Date.now() + 180000;
  while (Date.now() < parityDeadline) {
    parity = await readSnapshot(url);
    if (parity.model && parity.revision !== beforeParity) break;
    await sleep(200);
  }
  if (!parity?.model || parity.revision === beforeParity) throw new Error("structure refresh did not publish");
  evidence.phases.parity = {
    intervention: "rewrite tsconfig.json with the same bytes so the watcher records a tsconfig.json change and sets dependency_structure_changed",
    tsconfigBytesUnchanged: fs.readFileSync(tsconfigAbs).equals(tsconfigOriginal),
    revision: parity.revision,
    watch: parity.watch,
    hotEdit: hotEdits.at(-1) ?? null,
    watcher: summarize(parity.model),
    versusEditedModel: compare("parity watcher vs edited dui model", parity.model, editedModel.model),
    versusEditedMap: compare("parity watcher vs edited dui map", parity.model, editedMap.model),
  };
  save();
} catch (error) {
  evidence.failure = String(error && error.stack ? error.stack : error);
} finally {
  try {
    restore();
  } catch (error) {
    evidence.failure = `${evidence.failure ?? ""}\nrestore failed: ${error}`;
    restored = false;
  }
  evidence.restored = restored;
  evidence.restoreCheck = {
    forbiddenSha256: sha256(fs.readFileSync(forbiddenAbs)),
    forbiddenOriginalSha256: sha256(forbiddenOriginal),
    tsconfigSha256: sha256(fs.readFileSync(tsconfigAbs)),
    tsconfigOriginalSha256: sha256(tsconfigOriginal),
  };
  if (server && !server.killed) server.kill();
  save();
}

console.log(JSON.stringify({
  failure: evidence.failure,
  restored: evidence.restored,
  binaryAgrees: evidence.binaryAgrees,
  revision: evidence.revision,
  baseEqual: evidence.phases.base?.modelEqualsMap?.equal ?? null,
  baseFile: evidence.phases.base?.mapFileMatchesHistoricalBase ?? null,
  watcherBaseEqual: evidence.phases.watcherBase?.versusBaseMap?.equal ?? null,
  textEqual: evidence.phases.textEdit?.watcherVersusModel?.equal ?? null,
  textPaths: evidence.phases.textEdit?.watcherVersusModel?.paths ?? null,
  withoutDiagnosticsEqual: evidence.phases.textEdit?.watcherVersusModel?.withoutDiagnosticsEqual ?? null,
  modelHistorical: evidence.phases.textEdit?.modelMatchesHistoricalFresh ?? null,
  watcherHistorical: evidence.phases.textEdit?.watcherMatchesHistorical ?? null,
  parityEqual: evidence.phases.parity?.versusEditedModel?.equal ?? null,
  watcherDiagnostics: evidence.phases.textEdit?.watcher?.diagnosticCount ?? null,
  freshDiagnostics: evidence.phases.textEdit?.model?.diagnosticCount ?? null,
}));
if (evidence.failure || !evidence.restored) process.exit(1);
