// Read-only. Hash frozen model files and keep route/component pairs only.
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { cardRenderersFromModel } from "./run.mjs";

const workloads = [
  {
    id: "dui-site",
    bytes: 4246536,
    canonicalHash: "0b5c4acee4fe07d1a4c4ec34787b904810367becc12b34f63286d003d0d19a0d",
    archiveSha256: null,
    hashKind: "paired-canonical-no-strip",
  },
  {
    id: "astro-paper",
    bytes: 15642613,
    archiveSha256: "714e13842cacb8b25fe7b2a5a55c8274ce6047e10c70ee1cac0663f84dae55bc",
    canonicalHash: "f5f3abfdf10050d27b957ef5499a0d782f991cb1b3c654816e2939c4501613d9",
    hashKind: "file-archive",
  },
  {
    id: "shadcn-admin",
    bytes: 3771971,
    archiveSha256: "01ec99c98adb98d279a0d837b9105e5f9a75ca2359c5fb3c415591da32063fbd",
    canonicalHash: "1a208fd2e6c4b660d61c85bb7fbc4796151f6f6bf97025c9d84849e56835ceb4",
    hashKind: "file-archive",
  },
  {
    id: "shadcn-store",
    bytes: 7581348,
    archiveSha256: "c808f2435d4162e36e873f152f2bfae33b906a8e3e8c4fd7d76df299e781281a",
    canonicalHash: null,
    hashKind: "file-archive",
  },
];

function sha256(bytes) {
  return crypto.createHash("sha256").update(bytes).digest("hex");
}

function canon(value) {
  if (Array.isArray(value)) return value.map(canon);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, canon(value[key])]));
  }
  return value;
}

function pairedHash(model) {
  return sha256(Buffer.from(JSON.stringify(canon(model))));
}

function walk(dir, found, depth) {
  if (depth > 16) return;
  let entries = [];
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return;
  }
  for (const entry of entries) {
    if (entry.name === "node_modules" || entry.name === "target") continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, found, depth + 1);
    else if (entry.isFile() && (entry.name === "source-model.json" || entry.name === "base.json")) found.push(full);
  }
}

function diagnose(model) {
  if (!model || typeof model !== "object" || Array.isArray(model) || !Array.isArray(model.screens)) {
    return { reason: "no-screens", screenCount: null, missingComponent: null, conflictCount: 0 };
  }
  const seen = new Map();
  let missingComponent = 0;
  let emptyRoute = 0;
  const conflicts = [];
  for (const screen of model.screens) {
    if (!screen || typeof screen !== "object" || Array.isArray(screen)) {
      return { reason: "screen-not-object", screenCount: model.screens.length, missingComponent, conflictCount: conflicts.length };
    }
    const card = screen.route;
    const renderer = screen.component;
    if (typeof card !== "string" || card === "") {
      emptyRoute += 1;
      continue;
    }
    if (typeof renderer !== "string" || renderer === "") {
      missingComponent += 1;
      continue;
    }
    if (seen.has(card) && seen.get(card) !== renderer && conflicts.length < 12) conflicts.push(card);
    if (!seen.has(card)) seen.set(card, renderer);
  }
  return {
    reason: missingComponent ? "missing-component" : conflicts.length ? "route-conflict" : "ok",
    screenCount: model.screens.length,
    emptyRoute,
    missingComponent,
    distinctRoutes: seen.size,
    conflictCount: conflicts.length,
    conflictRoutes: conflicts,
    screenKeys: model.screens[0] && typeof model.screens[0] === "object" ? Object.keys(model.screens[0]).sort() : [],
  };
}

const roots = ["/home/user/h3-invalidation-paired/evidence", "/home/user/h3-invalidation-workloads"];
const files = [];
for (const root of roots) walk(root, files, 0);
const bySize = new Map();
for (const file of files) {
  const size = fs.statSync(file).size;
  const bucket = bySize.get(size) ?? [];
  bucket.push(file);
  bySize.set(size, bucket);
}

const report = {
  role: "frozen-route-component-map",
  extractor: "cardRenderersFromModel",
  searched: roots,
  candidateFiles: files.length,
  workloads: [],
};

for (const workload of workloads) {
  const candidates = bySize.get(workload.bytes) ?? [];
  const hashed = candidates.map((file) => {
    const bytes = fs.readFileSync(file);
    return { file, sha256: sha256(bytes), bytes: bytes.length };
  });
  const wantedSha = workload.archiveSha256;
  const shaMatches = wantedSha ? hashed.filter((row) => row.sha256 === wantedSha) : hashed;
  let verified = [];
  let pairs = null;
  let diagnosis = null;
  let canonicalComputed = null;
  if (workload.id === "dui-site") {
    for (const row of hashed) {
      const model = JSON.parse(fs.readFileSync(row.file, "utf8"));
      const hash = pairedHash(model);
      row.canonicalHash = hash;
      if (hash === workload.canonicalHash) verified.push(row);
    }
  } else {
    verified = shaMatches.map((row) => ({ ...row, archiveAgrees: true }));
  }
  if (verified.length) {
    const model = JSON.parse(fs.readFileSync(verified[0].file, "utf8"));
    canonicalComputed = workload.id === "dui-site" ? verified[0].canonicalHash : pairedHash(model);
    diagnosis = diagnose(model);
    pairs = cardRenderersFromModel(model);
    const uniqueShas = [...new Set(verified.map((row) => row.sha256))];
    if (uniqueShas.length !== 1) pairs = null;
    report.workloads.push({
      id: workload.id,
      available: uniqueShas.length === 1 && Array.isArray(pairs),
      bytes: workload.bytes,
      copies: verified.length,
      archiveSha256: uniqueShas.length === 1 ? uniqueShas[0] : null,
      archiveSha256Expected: workload.archiveSha256,
      archiveAgrees: workload.archiveSha256 ? uniqueShas.length === 1 && uniqueShas[0] === workload.archiveSha256 : null,
      canonicalHash: canonicalComputed,
      canonicalHashExpected: workload.canonicalHash,
      canonicalAgrees: workload.canonicalHash ? canonicalComputed === workload.canonicalHash : null,
      hashKind: workload.hashKind,
      identicalCopies: uniqueShas.length === 1,
      source: verified[0].file,
      sourcesSample: verified.slice(0, 6).map((row) => row.file),
      diagnosis,
      pairs: Array.isArray(pairs) ? pairs.map((row) => ({ route: row.card, component: row.renderer })) : null,
      pairCount: Array.isArray(pairs) ? pairs.length : 0,
      reason: Array.isArray(pairs) && uniqueShas.length === 1 ? "verified" : uniqueShas.length === 1 ? diagnosis?.reason ?? "extractor-rejected" : "copy-mismatch",
    });
  } else {
    report.workloads.push({
      id: workload.id,
      available: false,
      bytes: workload.bytes,
      copies: 0,
      sizeMatches: hashed.length,
      sizeMatchShas: [...new Set(hashed.map((row) => row.sha256))].slice(0, 8),
      archiveSha256Expected: workload.archiveSha256,
      canonicalHashExpected: workload.canonicalHash,
      pairs: null,
      pairCount: 0,
      reason: hashed.length ? "hash-mismatch" : "file-missing",
    });
  }
}

const out = process.argv[2];
fs.writeFileSync(out, `${JSON.stringify(report, null, 2)}\n`);
console.log(JSON.stringify(report.workloads.map((row) => ({
  id: row.id,
  available: row.available,
  copies: row.copies,
  pairCount: row.pairCount,
  reason: row.reason,
  archiveAgrees: row.archiveAgrees ?? null,
  canonicalAgrees: row.canonicalAgrees ?? null,
}))));
