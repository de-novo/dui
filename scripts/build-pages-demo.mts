/**
 * Build the GPUI WebAssembly viewer and publish a relative archive beside it.
 * SHOWCASE_PROJECTS=dui-site selects the local demo without upstream builds.
 */
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import {
  projects,
  checkoutProject,
  installProject,
  buildProject,
  type ShowcaseProject,
} from "./prepare-showcase.mts";
import { installCanvas } from "./showcase-canvas.mts";
import { installComparisons } from "./showcase-pack.mts";
import { decodeOverview } from "./lib/overview.ts";

const root = process.cwd();
const duiBin = process.env.DUI_BIN || path.join(root, "target", "release", "dui");
const fallbackBin = path.join(root, "target", "debug", "dui");
const binary = fs.existsSync(duiBin) ? duiBin : fallbackBin;
if (!fs.existsSync(binary)) {
  throw new Error(`dui binary not found at ${duiBin} or ${fallbackBin}; build cargo first`);
}

function pngDimensions(filePath: string): { width: number; height: number } | null {
  try {
    const fd = fs.openSync(filePath, "r");
    const buf = Buffer.alloc(24);
    const bytesRead = fs.readSync(fd, buf, 0, 24, 0);
    fs.closeSync(fd);
    if (bytesRead < 24) return null;
    const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    if (!sig.every((b, idx) => buf[idx] === b)) return null;
    const width = buf.readUInt32BE(16);
    const height = buf.readUInt32BE(20);
    return width > 0 && height > 0 ? { width, height } : null;
  } catch {
    return null;
  }
}

function enrichGraph(runDir: string): Record<string, unknown> {
  const graph = JSON.parse(fs.readFileSync(path.join(runDir, "graph.json"), "utf8")) as Record<
    string,
    unknown
  >;
  const reportPath = path.join(runDir, "report.json");
  if (!fs.existsSync(reportPath)) return graph;
  const report = JSON.parse(fs.readFileSync(reportPath, "utf8")) as Record<string, unknown>;
  const rawCells = Array.isArray(report.cells) ? report.cells : [];
  const enrichedCells = rawCells.map((rawCell) => {
    const c = rawCell as Record<string, unknown>;
    const img = typeof c.image === "string" ? c.image : null;
    const dims = img ? pngDimensions(path.join(runDir, img)) : null;
    const obs =
      c.observation && typeof c.observation === "object"
        ? (c.observation as Record<string, unknown>)
        : {};
    const entry: Record<string, unknown> = {
      path: c.path,
      scenario: c.scenario,
      state: c.state,
      width: c.width,
      planIndex: c.planIndex,
      status: c.status,
      reason: c.reason,
      image: img,
      locale: c.locale,
      overlay: c.overlay,
    };
    if (dims) {
      entry.imageWidth = dims.width;
      entry.imageHeight = dims.height;
    }
    if (obs.screenEvidence) entry.screenEvidence = obs.screenEvidence;
    if (typeof obs.redirectedTo === "string") entry.redirectedTo = obs.redirectedTo;
    if (Array.isArray(obs.renderTree)) entry.renderTree = obs.renderTree;
    if (obs.localeAudit && typeof obs.localeAudit === "object") {
      entry.localeAudit = obs.localeAudit;
    }
    return entry;
  });
  graph.cells = enrichedCells;
  // Static exports carry the captures and model, never the local execution bundle.
  delete graph.sourceInputs;
  if (fs.existsSync(path.join(runDir, "source-model.json")))
    graph.sourceModel = "source-model.json";
  if (fs.existsSync(path.join(runDir, "expanded-model.json")))
    graph.expandedModel = "expanded-model.json";
  if (report.screenDiscovery) graph.screenDiscovery = report.screenDiscovery;
  if (report.locales) graph.locales = report.locales;
  return graph;
}

async function waitForHttp(url: string, timeoutMs = 90_000): Promise<void> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    const ok = await new Promise<boolean>((resolve) => {
      const req = http.get(url, (res) => {
        res.resume();
        resolve((res.statusCode ?? 500) < 500);
      });
      req.on("error", () => resolve(false));
      req.setTimeout(1500, () => {
        req.destroy();
        resolve(false);
      });
    });
    if (ok) return;
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`Timed out waiting for ${url}`);
}

// Multi-route captures are optional. Comparison-only projects use their reviewed
// pack, so adding an example never executes its build scripts in Pages CI.
type OssShowcaseSpec = ShowcaseProject & { archive: NonNullable<ShowcaseProject["archive"]> };
const showcaseProjects = projects.filter((p): p is OssShowcaseSpec => p.archive !== undefined);

/**
 * Attach the committed iOS simulator and Android emulator captures of the source preview
 * fixture. Fails when a fixture changed after its capture, so a stale image is never shown.
 */
function attachNativeRecordings(sourceRun: string, env: NodeJS.ProcessEnv, tmpHome: string) {
  const recordings = path.join(root, "fixtures/source-preview-native/recordings");
  const sha256 = (file: string) => createHash("sha256").update(fs.readFileSync(file)).digest("hex");
  const graph = JSON.parse(fs.readFileSync(path.join(sourceRun, "graph.json"), "utf8")) as {
    nodes: Array<{ id: string; label: string; nativeSource?: { source: string } }>;
  };
  const snapshot = JSON.parse(fs.readFileSync(path.join(sourceRun, "snapshot.json"), "utf8"));
  const manifestDir = fs.mkdtempSync(path.join(tmpHome, "native-recordings-"));
  const captures = ["ios", "android"].map((runtime) => {
    const record = JSON.parse(fs.readFileSync(path.join(recordings, runtime + ".json"), "utf8"));
    const image = path.join(recordings, record.image);
    if (sha256(path.join(root, record.fixture)) !== record.sourceSha256)
      throw new Error(
        `${record.fixture} changed after its ${runtime} capture. Run the "Source preview native captures" workflow and commit its ${runtime}.png and ${runtime}.json.`,
      );
    if (sha256(path.join(root, record.host)) !== record.hostSha256)
      throw new Error(`${record.host} changed after its ${runtime} capture.`);
    if (sha256(image) !== record.imageSha256)
      throw new Error(`${record.image} does not match its recorded SHA-256.`);
    const node = graph.nodes.find((n) => n.nativeSource?.source === record.source);
    if (!node) throw new Error(`No source card for ${record.source}`);
    fs.copyFileSync(image, path.join(manifestDir, record.image));
    return {
      screenId: node.id,
      runtime,
      observedPath: node.label,
      width: record.width,
      image: record.image,
    };
  });
  const manifest = path.join(manifestDir, "recordings.json");
  fs.writeFileSync(manifest, JSON.stringify({ sourceSnapshot: snapshot.id, captures }));
  const result = spawnSync(binary, ["map", "attach", sourceRun, manifest], {
    encoding: "utf8",
    env,
  });
  if (result.status !== 0)
    throw new Error(`dui map attach failed: ${result.stderr || result.stdout}`);
  const run = JSON.parse(result.stdout) as { output: string; cells: Array<{ status: string }> };
  if (run.cells.length !== 2 || run.cells.some((cell) => cell.status !== "unverified"))
    throw new Error("Native recordings must stay unverified: " + result.stdout);
  return run.output;
}

function exportRunToArchive(
  runDir: string,
  dest: string,
  homeDir: string,
  licenseSourceDir?: string,
): { cells: number; verified: number } {
  fs.mkdirSync(dest, { recursive: true });
  const enriched = enrichGraph(runDir);
  fs.writeFileSync(path.join(dest, "graph.json"), JSON.stringify(enriched));
  fs.writeFileSync(path.join(dest, "overview.json"), JSON.stringify(decodeOverview(enriched)));

  const auditRes = spawnSync(binary, ["audit", runDir], {
    encoding: "utf8",
    env: { ...process.env, HOME: homeDir },
    maxBuffer: 16 * 1024 * 1024,
  });
  if (auditRes.stdout.trim()) {
    const audit = JSON.parse(auditRes.stdout);
    delete audit.run; // Absolute path to the build machine's temporary archive.
    fs.writeFileSync(path.join(dest, "audit.json"), JSON.stringify(audit));
  }

  if (fs.existsSync(path.join(runDir, "source-model.json"))) {
    fs.copyFileSync(path.join(runDir, "source-model.json"), path.join(dest, "source-model.json"));
  }
  if (fs.existsSync(path.join(runDir, "expanded-model.json"))) {
    fs.copyFileSync(
      path.join(runDir, "expanded-model.json"),
      path.join(dest, "expanded-model.json"),
    );
  }

  for (const entry of fs.readdirSync(runDir)) {
    if (entry.endsWith(".png")) {
      fs.copyFileSync(path.join(runDir, entry), path.join(dest, entry));
    }
  }

  if (licenseSourceDir) {
    const lic = fs.readdirSync(licenseSourceDir).find((name) => /^licen[sc]e(\.|$)/i.test(name));
    if (lic) {
      fs.copyFileSync(path.join(licenseSourceDir, lic), path.join(dest, "LICENSE"));
    }
  }

  const cells = Array.isArray(enriched.cells) ? enriched.cells : [];
  const verified = cells.filter(
    (c) => c && typeof c === "object" && (c as Record<string, unknown>).status === "verified",
  ).length;
  const populated = cells.filter(
    (c) =>
      c &&
      typeof c === "object" &&
      Array.isArray((c as Record<string, unknown>).renderTree) &&
      ((c as Record<string, unknown>).renderTree as unknown[]).length >= 10,
  ).length;
  const nodes = Array.isArray(enriched.nodes) ? enriched.nodes : [];
  const readyPreviews = nodes.filter((n) => {
    if (!n || typeof n !== "object") return false;
    const preview = (n as Record<string, unknown>).sourcePreview;
    if (!preview || typeof preview !== "object") return false;
    const scene = (preview as Record<string, unknown>).scene;
    return (
      (preview as Record<string, unknown>).status === "ready" &&
      scene &&
      typeof scene === "object" &&
      Array.isArray((scene as Record<string, unknown>).frames) &&
      ((scene as Record<string, unknown>).frames as unknown[]).length >= 2
    );
  }).length;
  // A source map from a native discovery adapter is evidence on its own: declarations with sources.
  const nativeDeclarations = nodes.filter(
    (n) => n && typeof n === "object" && (n as Record<string, unknown>).nativeSource,
  ).length;
  if (populated < 2 && readyPreviews < 2 && nativeDeclarations < 2) {
    throw new Error(
      `Refusing blank capture for ${path.basename(dest)}: only ${populated}/${cells.length} cells had >=10 rendered DOM nodes and ${readyPreviews} ready source previews`,
    );
  }
  return { cells: cells.length, verified };
}

function runCommandAsync(
  cmd: string,
  args: string[],
  opts: { env: NodeJS.ProcessEnv; timeoutMs: number },
): Promise<{ status: number; stdout: string; stderr: string }> {
  return new Promise((resolve, reject) => {
    const child = spawn(cmd, args, { env: opts.env, stdio: ["ignore", "pipe", "pipe"] });
    const outChunks: Buffer[] = [];
    const errChunks: Buffer[] = [];
    child.stdout.on("data", (d: Buffer) => outChunks.push(d));
    child.stderr.on("data", (d: Buffer) => errChunks.push(d));
    const timer = setTimeout(() => {
      child.kill("SIGTERM");
      reject(new Error(`Timed out after ${opts.timeoutMs}ms: ${cmd} ${args.join(" ")}`));
    }, opts.timeoutMs);
    child.on("error", (err) => {
      clearTimeout(timer);
      reject(err);
    });
    child.on("close", (code) => {
      clearTimeout(timer);
      resolve({
        status: code ?? 1,
        stdout: Buffer.concat(outChunks).toString("utf8"),
        stderr: Buffer.concat(errChunks).toString("utf8"),
      });
    });
  });
}

async function captureOssProject(
  spec: OssShowcaseSpec,
  repoDir: string,
  tmpHome: string,
  port: number,
): Promise<string> {
  const distDir = path.join(repoDir, spec.staticSubdir);
  if (spec.archive.kind !== "next-dev" && !fs.existsSync(distDir)) {
    buildProject(spec, repoDir);
  }
  if (spec.archive.kind === "static-build") {
    const manifestPath = path.join(distDir, "dui.json");
    const manifest = {
      host: "static",
      path: spec.archive.startPath || "/",
      widths: [375, 1280],
      routeSelector: "a[href]",
      discoverOverlays: true,
      maxRoutes: spec.archive.maxRoutes ?? 10,
    };
    fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2));
    try {
      const res = await runCommandAsync(binary, ["map", distDir, "--capture"], {
        env: { ...process.env, HOME: tmpHome },
        timeoutMs: 180_000,
      });
      const parsed = JSON.parse(res.stdout) as { output?: string };
      if (!parsed.output) {
        throw new Error(`Missing output for ${spec.key}: ${res.stderr || res.stdout}`);
      }
      return parsed.output;
    } finally {
      fs.rmSync(manifestPath, { force: true });
    }
  }

  const [cmd, ...cmdArgs] =
    spec.archive.kind === "vite-preview"
      ? [
          "pnpm",
          "exec",
          "vite",
          "preview",
          "--host",
          "127.0.0.1",
          "--port",
          String(port),
          "--strictPort",
        ]
      : [
          path.join(repoDir, "node_modules/.bin/next"),
          "dev",
          "-H",
          "127.0.0.1",
          "-p",
          String(port),
        ];
  const child = spawn(cmd, cmdArgs, {
    cwd: repoDir,
    stdio: "ignore",
    detached: true,
  });
  const manifestPath = path.join(repoDir, "dui.json");
  try {
    const baseUrl = `http://127.0.0.1:${port}`;
    await waitForHttp(baseUrl);
    const manifest = {
      host: "url",
      url: baseUrl,
      path: spec.archive.startPath || "/",
      widths: [375, 1280],
      routeSelector: "a[href]",
      discoverOverlays: true,
      maxRoutes: spec.archive.maxRoutes ?? 10,
    };
    fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2));
    const res = await runCommandAsync(binary, ["map", repoDir, "--capture"], {
      env: { ...process.env, HOME: tmpHome },
      timeoutMs: 240_000,
    });
    const parsed = JSON.parse(res.stdout) as { output?: string };
    if (!parsed.output) {
      throw new Error(`Missing output for ${spec.key}: ${res.stderr || res.stdout}`);
    }
    return parsed.output;
  } finally {
    fs.rmSync(manifestPath, { force: true });
    if (child.pid) {
      try {
        process.kill(-child.pid, "SIGTERM");
      } catch {
        // Process already exited.
      }
    }
  }
}

type ModelScreen = { id: string; route?: string; component: string; layoutChain?: string[] };
type ModelComponent = { id: string; root?: unknown };
type ModelEdge = { id: string; from: string; to?: { kind?: string; screen?: string } };
type ModelMotion = { id: string; target: string };
type ModelStyleEvidence = { screen?: string; [key: string]: unknown };
type ModelDocumentStyle = { styleEvidence?: ModelStyleEvidence[]; [key: string]: unknown };
type SourceModelDoc = {
  screens?: ModelScreen[];
  components?: ModelComponent[];
  edges?: ModelEdge[];
  motion?: ModelMotion[];
  documentStyle?: ModelDocumentStyle;
  [key: string]: unknown;
};

function normalizeRoutePath(route?: string): string | null {
  if (!route) return null;
  const trimmed = route.trim();
  if (!trimmed) return null;
  if (trimmed === "/") return "/";
  return trimmed.replace(/\/+$/, "") || "/";
}

function collectNodeIdsAndInstances(
  value: unknown,
  nodeIds: Set<string>,
  instanceComponents: Set<string>,
) {
  if (!value || typeof value !== "object") return;
  if (Array.isArray(value)) {
    for (const item of value) collectNodeIdsAndInstances(item, nodeIds, instanceComponents);
    return;
  }
  const obj = value as Record<string, unknown>;
  if (typeof obj.kind === "string" && typeof obj.id === "string") {
    nodeIds.add(obj.id);
    if (obj.kind === "instance" && typeof obj.component === "string") {
      instanceComponents.add(obj.component);
    }
  }
  for (const child of Object.values(obj)) {
    if (child && typeof child === "object") {
      collectNodeIdsAndInstances(child, nodeIds, instanceComponents);
    }
  }
}

function selectKeepScreenIds(
  screens: ModelScreen[],
  maxScreens: number,
  preferredRoutes: Set<string>,
): Set<string> {
  const chosen: string[] = [];
  const chosenSet = new Set<string>();
  const add = (screen: ModelScreen) => {
    if (chosen.length >= maxScreens || chosenSet.has(screen.id)) return;
    chosenSet.add(screen.id);
    chosen.push(screen.id);
  };
  for (const screen of screens) {
    const norm = normalizeRoutePath(screen.route);
    if (norm && preferredRoutes.has(norm)) add(screen);
  }
  for (const screen of screens) {
    add(screen);
  }
  return chosenSet;
}

function pruneSourceModelDoc(doc: SourceModelDoc, keepScreenIds: Set<string>): SourceModelDoc {
  const screens = (doc.screens ?? []).filter((s) => keepScreenIds.has(s.id));
  const componentsById = new Map((doc.components ?? []).map((c) => [c.id, c]));
  const keepComponentIds = new Set<string>();
  const queue: string[] = [];
  const enqueue = (id: string) => {
    if (keepComponentIds.has(id) || !componentsById.has(id)) return;
    keepComponentIds.add(id);
    queue.push(id);
  };
  for (const screen of screens) {
    enqueue(screen.component);
    for (const layoutId of screen.layoutChain ?? []) enqueue(layoutId);
  }
  const keepNodeIds = new Set<string>();
  while (queue.length > 0) {
    const id = queue.shift()!;
    const component = componentsById.get(id);
    if (!component) continue;
    const refs = new Set<string>();
    collectNodeIdsAndInstances(component.root, keepNodeIds, refs);
    for (const ref of refs) enqueue(ref);
  }
  const components = (doc.components ?? []).filter((c) => keepComponentIds.has(c.id));
  const edges = (doc.edges ?? []).filter(
    (edge) =>
      keepNodeIds.has(edge.from) &&
      (edge.to?.kind !== "screen" || (edge.to.screen ? keepScreenIds.has(edge.to.screen) : false)),
  );
  const motion = (doc.motion ?? []).filter((m) => keepNodeIds.has(m.target));
  const documentStyle = doc.documentStyle
    ? {
        ...doc.documentStyle,
        ...(Array.isArray(doc.documentStyle.styleEvidence)
          ? {
              styleEvidence: doc.documentStyle.styleEvidence.filter(
                (entry) => !entry.screen || keepScreenIds.has(entry.screen),
              ),
            }
          : {}),
      }
    : undefined;
  return {
    ...doc,
    screens,
    components,
    ...(documentStyle ? { documentStyle } : {}),
    ...(doc.edges ? { edges } : {}),
    ...(doc.motion ? { motion } : {}),
  };
}

function pruneGraphToScreens(
  graph: Record<string, unknown>,
  screens: ModelScreen[],
): Record<string, unknown> {
  const keepScreenIds = new Set(screens.map((s) => s.id));
  const keepRoutes = new Set(
    screens
      .map((s) => normalizeRoutePath(s.route))
      .filter((route): route is string => Boolean(route)),
  );
  const nodes = Array.isArray(graph.nodes)
    ? (graph.nodes as Array<{ id?: string; kind?: string; path?: string; screenId?: string }>)
    : [];
  const keptNodes = nodes.filter((node) => {
    if (node.kind && node.kind !== "screen") return true;
    if (node.screenId && keepScreenIds.has(node.screenId)) return true;
    if (
      node.id &&
      (keepScreenIds.has(node.id) || keepScreenIds.has(node.id.replace(/^screen:/, "")))
    )
      return true;
    const norm = normalizeRoutePath(node.path);
    return Boolean(norm && keepRoutes.has(norm));
  });
  const keepGraphIds = new Set(
    keptNodes.map((n) => n.id).filter((id): id is string => Boolean(id)),
  );
  const edges = Array.isArray(graph.edges)
    ? (graph.edges as Array<{ source?: string; target?: string }>).filter(
        (e) =>
          Boolean(e.source && keepGraphIds.has(e.source)) &&
          Boolean(e.target && keepGraphIds.has(e.target)),
      )
    : [];
  return {
    ...graph,
    nodes: keptNodes,
    edges,
  };
}

// Capture runs can contain only browser evidence. Map the same sources separately
// so the GPUI graph always names real model screens and their relationships.
async function exportModel(
  key: string,
  args: string[],
  archiveDir: string,
  home: string,
  options?: { maxScreens?: number; startPath?: string },
) {
  const adapter = path.join(root, "adapters/render-gpui");
  const res = await runCommandAsync(binary, ["map", ...args], {
    env: { ...process.env, HOME: home },
    timeoutMs: 300_000,
  });
  if (!res.stdout.trim()) {
    throw new Error(`dui map produced no report for ${key}: ${res.stderr}`);
  }
  const report = JSON.parse(res.stdout) as { output?: string; sourceModelError?: string };
  if (!report.output || report.sourceModelError) {
    throw new Error(
      `dui map failed for ${key}: ${report.sourceModelError ?? (res.stderr || res.stdout)}`,
    );
  }
  const dest = path.join(archiveDir, key);
  fs.mkdirSync(dest, { recursive: true });
  let graph = JSON.parse(fs.readFileSync(path.join(report.output, "graph.json"), "utf8")) as Record<
    string,
    unknown
  >;
  for (const file of ["source-model.json", "expanded-model.json", "source-inputs.json"]) {
    const source = path.join(report.output, file);
    if (fs.existsSync(source)) fs.copyFileSync(source, path.join(dest, file));
  }
  const sourceModelPath = path.join(dest, "source-model.json");
  const expandedModelPath = path.join(dest, "expanded-model.json");
  if (!fs.existsSync(sourceModelPath) || !fs.existsSync(expandedModelPath)) {
    throw new Error(`dui map did not emit source-model.json and expanded-model.json for ${key}`);
  }
  if (key === "workspace" || key === "dispatch") {
    for (const field of ["diff", "comments"]) {
      const file = field + ".json";
      fs.copyFileSync(path.join(adapter, "fixtures/showcase", key, file), path.join(dest, file));
      graph[field] = file;
    }
  } else if (fs.existsSync(path.join(dest, "graph.json"))) {
    // Browser captures have their own IDs and can include runtime-only screens.
    fs.renameSync(path.join(dest, "graph.json"), path.join(dest, "capture.json"));
  }
  const expandedDoc = JSON.parse(fs.readFileSync(expandedModelPath, "utf8")) as SourceModelDoc;
  const totalScreens = expandedDoc.screens?.length ?? 0;
  if (totalScreens === 0 || (expandedDoc.components?.length ?? 0) === 0) {
    throw new Error(`Empty expanded-model.json for ${key}`);
  }
  let keptScreens = totalScreens;
  if (options?.maxScreens && totalScreens > options.maxScreens) {
    const preferredRoutes = new Set<string>(["/"]);
    const startNorm = normalizeRoutePath(options.startPath);
    if (startNorm) preferredRoutes.add(startNorm);
    const capturePath = path.join(dest, "capture.json");
    if (fs.existsSync(capturePath)) {
      const captureGraph = JSON.parse(fs.readFileSync(capturePath, "utf8")) as {
        cells?: Array<{ path?: string }>;
      };
      for (const cell of captureGraph.cells ?? []) {
        const norm = normalizeRoutePath(cell.path);
        if (norm) preferredRoutes.add(norm);
      }
    }
    const keepScreenIds = selectKeepScreenIds(
      expandedDoc.screens ?? [],
      options.maxScreens,
      preferredRoutes,
    );
    const prunedExpanded = pruneSourceModelDoc(expandedDoc, keepScreenIds);
    const sourceDoc = JSON.parse(fs.readFileSync(sourceModelPath, "utf8")) as SourceModelDoc;
    const prunedSource = pruneSourceModelDoc(sourceDoc, keepScreenIds);
    fs.writeFileSync(expandedModelPath, JSON.stringify(prunedExpanded));
    fs.writeFileSync(sourceModelPath, JSON.stringify(prunedSource));
    graph = pruneGraphToScreens(graph, prunedExpanded.screens ?? []);
    keptScreens = prunedExpanded.screens?.length ?? 0;
  }
  fs.writeFileSync(path.join(dest, "graph.json"), JSON.stringify(graph));
  fs.writeFileSync(path.join(dest, "overview.json"), JSON.stringify(decodeOverview(graph)));
  console.log(`[pages-demo] exported model for ${key}: ${keptScreens}/${totalScreens} screens`);
}

async function main() {
  fs.copyFileSync(path.join(root, "scripts/install"), path.join(root, "site/install"));
  const demoDir = path.join(root, "site", "demo");
  const archiveDir = path.join(demoDir, "archive");
  if (
    process.env.DUI_SKIP_TRUNK_BUILD !== "1" ||
    !fs.existsSync(path.join(demoDir, "index.html"))
  ) {
    execFileSync(
      "trunk",
      [
        "build",
        "--release",
        "--locked",
        "--cargo-profile",
        "release-wasm",
        "--public-url",
        "./",
        "--dist",
        demoDir,
      ],
      { cwd: path.join(root, "adapters/render-gpui"), stdio: "inherit" },
    );
  }
  fs.mkdirSync(archiveDir, { recursive: true });

  const tmpHome = fs.mkdtempSync(path.join(os.tmpdir(), "dui-pages-demo-"));
  const ossCacheRoot = process.env.OSS_CACHE_DIR || path.join(tmpHome, "oss-repos");
  const filterRaw = process.env.SHOWCASE_PROJECTS?.trim();
  const filterSet = filterRaw ? new Set(filterRaw.split(",").map((s) => s.trim())) : null;
  const runs: Array<Record<string, unknown>> = [];

  try {
    await exportModel(
      "workspace",
      ["adapters/render-gpui/fixtures/workspace", "--entry", "App.tsx"],
      archiveDir,
      tmpHome,
    );
    await exportModel("dispatch", ["examples/dispatch"], archiveDir, tmpHome);
    runs.push(
      { key: "workspace", project: "Workspace · TSX" },
      { key: "dispatch", project: "Dispatch · HTML + CSS" },
    );
    // All landing page notices must resolve even in a filtered build.
    for (const spec of projects) {
      const dest = path.join(archiveDir, spec.key);
      fs.mkdirSync(dest, { recursive: true });
      fs.copyFileSync(
        path.join(root, "fixtures/showcase", spec.key, "LICENSE"),
        path.join(dest, "LICENSE"),
      );
    }
    const selected = showcaseProjects.filter((spec) => !filterSet || filterSet.has(spec.key));
    const prepared = selected.map((spec, idx) => {
      console.log(`[pages-demo] preparing ${spec.project} (${spec.license})...`);
      const repoDir = checkoutProject(spec, ossCacheRoot);
      installProject(spec, repoDir);
      const subHome = path.join(tmpHome, `home-${spec.key}`);
      fs.mkdirSync(subHome, { recursive: true });
      return { spec, repoDir, subHome, port: 4310 + idx };
    });

    const batchSize = 3;
    for (let i = 0; i < prepared.length; i += batchSize) {
      const batch = prepared.slice(i, i + batchSize);
      const results = await Promise.all(
        batch.map(async ({ spec, repoDir, subHome, port }) => {
          const runDir = await captureOssProject(spec, repoDir, subHome, port);
          const stats = exportRunToArchive(
            runDir,
            path.join(archiveDir, spec.key),
            subHome,
            repoDir,
          );
          if (
            spec.archive.kind === "next-dev" &&
            !fs.existsSync(path.join(repoDir, spec.staticSubdir, "BUILD_ID"))
          ) {
            buildProject(spec, repoDir);
          }
          await exportModel(spec.key, [repoDir], archiveDir, subHome, {
            maxScreens: spec.archive.maxRoutes ?? 10,
            startPath: spec.archive.startPath || spec.route || "/",
          });
          console.log(
            `[pages-demo] exported ${spec.key}: ${stats.cells} cells (${stats.verified} verified)`,
          );
          return {
            key: spec.key,
            projectId: "oss-" + spec.key,
            project: spec.project,
            branch: spec.license + " · " + spec.stack,
            version: spec.commit.slice(0, 8),
            diffWith: [],
            liveAvailable: false,
          };
        }),
      );
      runs.push(...results);
    }

    for (const spec of projects) {
      if (!spec.canvasSha256 || (filterSet && !filterSet.has(spec.key))) continue;
      installCanvas(
        spec,
        path.join(root, "fixtures/showcase", spec.key),
        path.join(archiveDir, spec.key),
      );
      runs.push({
        key: spec.key,
        projectId: "oss-" + spec.key,
        project: spec.name,
        branch: spec.license + " · " + spec.stack,
        version: spec.commit.slice(0, 8),
        diffWith: [],
        liveAvailable: false,
        captureOnly: true,
      });
    }
    installComparisons(archiveDir, runs, filterSet);

    if (!filterSet || filterSet.has("locale-products")) {
      const key = "locale-products";
      const project = path.join(tmpHome, key);
      const home = path.join(tmpHome, "home-" + key);
      fs.mkdirSync(home);
      fs.cpSync(path.join(root, "examples", key), project, {
        recursive: true,
        filter: (file) => ![".next", "node_modules", "next-env.d.ts"].includes(path.basename(file)),
      });
      const env = { ...process.env, NEXT_TELEMETRY_DISABLED: "1" };
      execFileSync("npm", ["ci", "--ignore-scripts", "--no-audit", "--no-fund"], {
        cwd: project,
        env,
        stdio: "inherit",
      });
      execFileSync("npm", ["run", "build"], { cwd: project, env, stdio: "inherit" });
      const result = await runCommandAsync(binary, ["map", project, "--capture"], {
        env: { ...env, HOME: home },
        timeoutMs: 180_000,
      });
      if (result.status !== 0) throw new Error(key + ": " + (result.stderr || result.stdout));
      const report = JSON.parse(result.stdout);
      if (!report.output || report.sourceModelError)
        throw new Error(report.sourceModelError ?? "Missing locale product map");
      const stats = exportRunToArchive(report.output, path.join(archiveDir, key), home, root);
      console.log(`[pages-demo] exported ${key}: ${stats.verified}/${stats.cells} verified`);
      runs.push({
        key,
        projectId: key,
        project: "Fieldnotes · English & 한국어",
        branch: "Apache-2.0 · Next.js",
        version: "EN / KO",
        diffWith: [],
        liveAvailable: false,
      });
    }

    // Map the site and its baseline and keep an independent capture diff for the inspector.
    {
      console.log("[pages-demo] capturing dui.sh official site (current + baseline diff)...");
      const currentSiteDir = path.join(tmpHome, "site-current");
      fs.cpSync(path.join(root, "site"), currentSiteDir, {
        recursive: true,
        filter: (src) => !src.endsWith(path.join("site", "demo")),
      });
      // The standalone site capture excludes demo/ (which itself contains this
      // capture). Only HTML pages belong to its graph, never notices or images.
      const scenarios = fs
        .readdirSync(currentSiteDir)
        .filter((file) => file.endsWith(".html") && file !== "index.html")
        .sort()
        .map((file) => ({ path: "/" + file }));
      const profile = JSON.stringify({
        path: "/",
        scenarios,
        maxRoutes: 1 + scenarios.length,
        discoverOverlays: true,
      });
      fs.writeFileSync(path.join(currentSiteDir, "dui.json"), profile);
      const siteHome = path.join(tmpHome, "home-dui-site");
      fs.mkdirSync(siteHome, { recursive: true });
      const res = await runCommandAsync(binary, ["map", currentSiteDir, "--capture"], {
        env: { ...process.env, HOME: siteHome },
        timeoutMs: 120_000,
      });
      const parsed = JSON.parse(res.stdout) as { output?: string };
      if (!parsed.output) {
        throw new Error(`Failed capturing dui.sh site: ${res.stderr || res.stdout}`);
      }
      const currentRunDir = parsed.output;
      const stats = exportRunToArchive(
        currentRunDir,
        path.join(archiveDir, "dui-site"),
        siteHome,
        root,
      );
      fs.rmSync(path.join(currentSiteDir, "dui.json"));
      await exportModel("dui-site", [currentSiteDir], archiveDir, siteHome);
      if (stats.verified !== stats.cells || stats.cells < 2 * (1 + scenarios.length))
        throw new Error("Incomplete site capture " + JSON.stringify(stats));
      console.log(
        `[pages-demo] exported dui-site: ${stats.cells} cells (${stats.verified} verified)`,
      );

      // Build a baseline variant of site/ (pre-showcase hero + without the project gallery)
      // so visitors can interactively toggle Before / After / Render / Pixel Overlay diff.
      const baselineSiteDir = path.join(tmpHome, "site-baseline");
      fs.cpSync(path.join(root, "site"), baselineSiteDir, {
        recursive: true,
        filter: (src) => !src.endsWith(path.join("site", "demo")),
      });
      fs.writeFileSync(path.join(baselineSiteDir, "dui.json"), profile);
      const baseIndexPath = path.join(baselineSiteDir, "index.html");
      let baseHtml = fs.readFileSync(baseIndexPath, "utf8");
      baseHtml = baseHtml.replace(
        /<section class="section" id="live-oss-showcase">[\s\S]*?<\/section>/,
        "",
      );
      baseHtml = baseHtml.replace(
        '<h1 data-i18n="heroTitle">Make the code the single source of truth for development and UI.</h1>',
        "<h1>Deterministic UI review from your real compiler.</h1>",
      );
      fs.writeFileSync(baseIndexPath, baseHtml);

      const baseHome = path.join(tmpHome, "home-dui-site-baseline");
      fs.mkdirSync(baseHome, { recursive: true });
      const baseRes = await runCommandAsync(binary, ["map", baselineSiteDir, "--capture"], {
        env: { ...process.env, HOME: baseHome },
        timeoutMs: 120_000,
      });
      const baseParsed = JSON.parse(baseRes.stdout) as { output?: string };
      if (baseParsed.output) {
        const baseStats = exportRunToArchive(
          baseParsed.output,
          path.join(archiveDir, "dui-site-baseline"),
          baseHome,
          root,
        );
        fs.rmSync(path.join(baselineSiteDir, "dui.json"));
        await exportModel("dui-site-baseline", [baselineSiteDir], archiveDir, baseHome);
        if (baseStats.verified !== baseStats.cells || baseStats.cells < 2 * (1 + scenarios.length))
          throw new Error("Incomplete baseline capture " + JSON.stringify(baseStats));
        console.log(
          `[pages-demo] exported dui-site-baseline: ${baseStats.cells} cells (${baseStats.verified} verified)`,
        );

        const diffsDir = path.join(archiveDir, "diffs");
        fs.mkdirSync(diffsDir, { recursive: true });
        const diffRes = await runCommandAsync(
          binary,
          ["diff", baseParsed.output, currentRunDir, "--overlay-dir", diffsDir],
          { env: { ...process.env, HOME: siteHome }, timeoutMs: 60_000 },
        );
        if (diffRes.stdout.trim()) {
          const diffJson = JSON.parse(diffRes.stdout) as Record<string, unknown>;
          // The run snapshots contain private build paths. Only the public keys
          // and the diff itself belong in the static archive.
          delete diffJson.before;
          delete diffJson.after;
          diffJson.beforeRunKey = "dui-site-baseline";
          diffJson.afterRunKey = "dui-site";
          const normalizeOverlay = (entry: unknown) => {
            if (!entry || typeof entry !== "object") return;
            const obj = entry as Record<string, unknown>;
            const pd = obj.pixelDiff as Record<string, unknown> | undefined;
            if (pd && typeof pd.overlayImage === "string") {
              pd.overlayImage = path.basename(pd.overlayImage);
            }
          };
          for (const key of ["changed", "added", "removed", "unchanged"]) {
            const arr = diffJson[key];
            if (Array.isArray(arr)) arr.forEach(normalizeOverlay);
          }
          if (Array.isArray(diffJson.screens)) {
            for (const screen of diffJson.screens) {
              if (screen && typeof screen === "object") {
                const screenCells = (screen as Record<string, unknown>).cells;
                if (Array.isArray(screenCells)) screenCells.forEach(normalizeOverlay);
              }
            }
          }
          fs.writeFileSync(
            path.join(diffsDir, "dui-site-baseline__dui-site.json"),
            JSON.stringify(diffJson),
          );
          console.log("[pages-demo] exported static diff: dui-site-baseline__dui-site.json");
        }

        runs.push({
          key: "dui-site",
          projectId: "oss-dui-site",
          project: "dui.sh",
          branch: "Apache-2.0 · Zero-dep HTML",
          version: "Current capture",
          diffWith: diffRes.stdout.trim() ? ["dui-site-baseline"] : [],
          liveAvailable: false,
        });
        runs.push({
          key: "dui-site-baseline",
          projectId: "oss-dui-site",
          project: "dui.sh baseline",
          branch: "Apache-2.0 · Zero-dep HTML",
          version: "Baseline capture",
          diffWith: [],
          liveAvailable: false,
        });
      } else {
        runs.push({
          key: "dui-site",
          projectId: "oss-dui-site",
          project: "dui.sh",
          branch: "Apache-2.0 · Zero-dep HTML",
          version: "Self-dogfooded · 1 modal",
          liveAvailable: false,
        });
      }
    }

    if (!filterSet || filterSet.has("native-source-preview")) {
      console.log("[pages-demo] compiling SwiftUI & Compose portable source preview showcase...");
      const previewProjectDir = path.join(tmpHome, "native-source-preview");
      fs.mkdirSync(path.join(previewProjectDir, "ios"), { recursive: true });
      fs.mkdirSync(path.join(previewProjectDir, "android"), { recursive: true });
      fs.copyFileSync(
        path.join(root, "fixtures/source-preview/Settings.swift"),
        path.join(previewProjectDir, "ios/Settings.swift"),
      );
      fs.copyFileSync(
        path.join(root, "fixtures/source-preview/Settings.kt"),
        path.join(previewProjectDir, "android/Settings.kt"),
      );
      fs.writeFileSync(
        path.join(previewProjectDir, "dui.json"),
        JSON.stringify(
          {
            sourcePreviews: [
              { source: "ios/Settings.swift", entry: "Settings" },
              { source: "android/Settings.kt", entry: "example.Settings" },
            ],
          },
          null,
          2,
        ),
      );
      const previewHome = path.join(tmpHome, "home-native-source-preview");
      fs.mkdirSync(previewHome, { recursive: true });
      const previewEnv: NodeJS.ProcessEnv = { ...process.env, HOME: previewHome };
      delete previewEnv.ANDROID_HOME;
      delete previewEnv.ANDROID_SDK_ROOT;
      const previewRes = await runCommandAsync(binary, ["map", previewProjectDir, "--capture"], {
        env: previewEnv,
        timeoutMs: 180_000,
      });
      const previewParsed = JSON.parse(previewRes.stdout) as { output?: string };
      if (!previewParsed.output) {
        throw new Error(
          `Failed compiling native source preview showcase: ${previewRes.stderr || previewRes.stdout}`,
        );
      }
      const attached = attachNativeRecordings(previewParsed.output, previewEnv, tmpHome);
      exportRunToArchive(
        attached,
        path.join(archiveDir, "native-source-preview"),
        previewHome,
        root,
      );
      console.log(
        "[pages-demo] exported native-source-preview: SwiftUI + Compose with native captures",
      );
      runs.push({
        key: "native-source-preview",
        projectId: "oss-native-source-preview",
        project: "SwiftUI & Compose (native captures)",
        branch: "Apache-2.0 · Swift 6 + Kotlin 2",
        version: "iPhone simulator + Android emulator",
        diffWith: [],
        liveAvailable: false,
        captureOnly: true,
      });
    }

    if (!filterSet || filterSet.has("home-assistant-ios")) {
      // Mapped and captured on macOS by the "SwiftUI screen discovery" workflow; see
      // fixtures/home-assistant-ios/provenance.json.
      const fixture = path.join(root, "fixtures/home-assistant-ios");
      const provenance = JSON.parse(fs.readFileSync(path.join(fixture, "provenance.json"), "utf8"));
      for (const capture of provenance.captures as Array<{ imageSha256: string }>) {
        const matches = fs
          .readdirSync(fixture)
          .filter((name) => name.endsWith(".png"))
          .filter(
            (name) =>
              createHash("sha256")
                .update(fs.readFileSync(path.join(fixture, name)))
                .digest("hex") === capture.imageSha256,
          );
        if (matches.length !== 1)
          throw new Error("home-assistant-ios capture does not match provenance");
      }
      exportRunToArchive(fixture, path.join(archiveDir, "home-assistant-ios"), tmpHome, fixture);
      console.log(
        `[pages-demo] exported home-assistant-ios: ${provenance.declarations} SwiftUI declarations`,
      );
      runs.push({
        key: "home-assistant-ios",
        projectId: "oss-home-assistant-ios",
        project: "home-assistant/iOS (SwiftUI)",
        branch: `Apache-2.0 · ${String(provenance.commit).slice(0, 7)}`,
        version: "Index store map + simulator capture",
        diffWith: [],
        liveAvailable: false,
        captureOnly: true,
      });
    }

    fs.writeFileSync(path.join(archiveDir, "runs.json"), JSON.stringify(runs, null, 2));

    console.log(
      JSON.stringify({
        status: "ok",
        demoDir,
        count: runs.length,
        projects: runs.map((r) => r.key),
      }),
    );
  } finally {
    fs.rmSync(tmpHome, { recursive: true, force: true });
  }
}

await main();
