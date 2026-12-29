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
import { stateScreens, verifyStateScreen, verifyStateBytes } from "./lib/pagesStateModels.ts";
import { verifyApps } from "./lib/pagesApps.ts";
import { selectKeepScreenIds, pruneGraphToScreens } from "./lib/pagesGraph.ts";
import {
  SCREEN_EXECUTION_MS,
  viewportTimeoutMs,
  pruneSourceModelDoc,
  type ModelScreen,
  type SourceModelDoc,
} from "./lib/pagesModel.ts";
import { preparePublicModel, assertPublicModel } from "./lib/pagesPublicModel.ts";
import { writePublicRuns } from "./lib/pagesProjects.ts";
import { projectArchiveImages, stageProductImages } from "./lib/pagesProductImages.ts";
import { projectArchiveFonts } from "./lib/pagesFonts.ts";
import { decodeOverview } from "./lib/overview.ts";

const root = process.cwd();
const duiBin = process.env.DUI_BIN || path.join(root, "target", "release", "dui");
const fallbackBin = path.join(root, "target", "debug", "dui");
const binary = fs.existsSync(duiBin) ? duiBin : fallbackBin;

type ShowcaseProject = {
  key: string;
  name: string;
  project: string;
  commit: string;
  license: string;
  stack: string;
  staticSubdir: string;
  route: string;
  canvasSha256?: string;
  archive?: {
    kind: "static-build" | "vite-preview" | "next-dev";
    maxRoutes: number;
    modelRoutes?: string[];
    startPath?: string;
  };
};
const projects: ShowcaseProject[] = JSON.parse(
  fs.readFileSync(new URL("showcase-projects.json", import.meta.url), "utf8"),
).projects;

/** Checkouts, builds and committed packs belong to the Rust tool, which checks the catalog. */
function showcase(args: string[], input = ""): string {
  return execFileSync(
    "cargo",
    ["run", "--quiet", "--locked", "-p", "dui-check", "--example", "showcase", "--", ...args],
    {
      cwd: root,
      encoding: "utf8",
      input,
      maxBuffer: 64 * 1024 * 1024,
      stdio: ["pipe", "pipe", "inherit"],
    },
  );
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
  enriched = enrichGraph(runDir),
): { cells: number; verified: number } {
  fs.mkdirSync(dest, { recursive: true });
  assertPublicModel(enriched, [homeDir, runDir]);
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
    assertPublicModel(audit, [homeDir, runDir]);
    fs.writeFileSync(path.join(dest, "audit.json"), JSON.stringify(audit));
  }

  if (fs.existsSync(path.join(runDir, "source-model.json"))) {
    publishModel(
      path.join(runDir, "source-model.json"),
      path.join(dest, "source-model.json"),
      homeDir,
    );
  }
  if (!enriched.viewportModels && fs.existsSync(path.join(runDir, "expanded-model.json"))) {
    publishModel(
      path.join(runDir, "expanded-model.json"),
      path.join(dest, "expanded-model.json"),
      homeDir,
    );
  }

  for (const entry of fs.readdirSync(runDir)) {
    if (entry.endsWith(".png") && !entry.startsWith("asset-")) {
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

/** The path, width and reason of each cell an exported archive could not verify. */
function unverifiedCells(archive: string): string {
  const { cells } = JSON.parse(fs.readFileSync(path.join(archive, "graph.json"), "utf8")) as {
    cells: { path: string; width: number; status: string; reason?: string }[];
  };
  return JSON.stringify(
    cells
      .filter(({ status }) => status !== "verified")
      .map(({ path, width, reason }) => ({ path, width, reason })),
  );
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
    showcase(["prepare", "--root", path.dirname(repoDir), "--rebuild", spec.key]);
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

// Capture runs can contain only browser evidence. Map the same sources separately
// so the GPUI graph always names real model screens and their relationships.
type PagesModelOptions = {
  maxScreens?: number;
  startPath?: string;
  modelRoutes?: string[];
};

async function exportModel(
  key: string,
  args: string[],
  archiveDir: string,
  home: string,
  options?: PagesModelOptions,
) {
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
  await exportMappedModel(key, report.output, archiveDir, home, options);
}

export async function exportMappedModel(
  key: string,
  runDir: string,
  archiveDir: string,
  home: string,
  options?: PagesModelOptions,
) {
  const adapter = path.join(root, "adapters/render-gpui");
  const dest = path.join(archiveDir, key);
  fs.mkdirSync(dest, { recursive: true });
  let graph = JSON.parse(fs.readFileSync(path.join(runDir, "graph.json"), "utf8")) as Record<
    string,
    unknown
  >;
  delete graph.sourceInputs;
  if (key === "workspace") {
    fs.copyFileSync(
      path.join(adapter, "fixtures/showcase/workspace/source-inputs.json"),
      path.join(dest, "source-inputs.json"),
    );
    graph.sourceInputs = "source-inputs.json";
  }
  const sourceModelPath = path.join(runDir, "source-model.json");
  const expansionInput = path.join(runDir, "pages-source-model.json");
  const expandedModelPath = path.join(runDir, "expanded-model.json");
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
  const sourceDoc = JSON.parse(fs.readFileSync(sourceModelPath, "utf8")) as SourceModelDoc;
  const screens: ModelScreen[] = sourceDoc.screens ?? [];
  const totalScreens = screens.length;
  if (totalScreens === 0 || (sourceDoc.components?.length ?? 0) === 0) {
    throw new Error(`Empty source-model.json for ${key}`);
  }
  let keptScreens = totalScreens;
  if (options?.maxScreens && (options.modelRoutes || totalScreens > options.maxScreens)) {
    const capturePath = path.join(dest, "capture.json");
    const capture = fs.existsSync(capturePath)
      ? JSON.parse(fs.readFileSync(capturePath, "utf8"))
      : {};
    const keepScreenIds = selectKeepScreenIds(
      screens,
      options.maxScreens,
      options.startPath,
      capture.cells,
      graph.screenDiscovery as { navigationTargets?: Record<string, unknown> } | undefined,
      options.modelRoutes,
    );
    const prunedSource = pruneSourceModelDoc(sourceDoc, keepScreenIds);
    fs.writeFileSync(expansionInput, JSON.stringify(prunedSource));
    graph = pruneGraphToScreens(graph, prunedSource.screens ?? []);
    keptScreens = prunedSource.screens?.length ?? 0;
  } else {
    // Keep assets and local execution inputs beside the private CLI input.
    fs.copyFileSync(sourceModelPath, expansionInput);
  }
  publishModel(expansionInput, path.join(dest, "source-model.json"), home);
  assertPublicModel(graph, [home, runDir]);
  await expandViewports(key, expansionInput, dest, home, keptScreens, graph);
  fs.writeFileSync(path.join(dest, "graph.json"), JSON.stringify(graph));
  fs.writeFileSync(path.join(dest, "overview.json"), JSON.stringify(decodeOverview(graph)));
  console.log(`[pages-demo] exported model for ${key}: ${keptScreens}/${totalScreens} screens`);
}

function publishModel(
  input: string,
  output: string,
  home: string,
  expanded = false,
  products = false,
) {
  const model = JSON.parse(fs.readFileSync(input, "utf8"));
  if (expanded && model.environment?.scrollbar?.type !== "overlay")
    throw Error("Missing Pages overlay environment");
  projectArchiveImages(model, products);
  projectArchiveFonts(model);
  preparePublicModel(model);
  assertPublicModel(model, [home, path.dirname(input), root, os.homedir()]);
  fs.writeFileSync(output, JSON.stringify(model));
  return model;
}

export async function expandViewports(
  key: string,
  expansionInput: string,
  dest: string,
  home: string,
  keptScreens: number,
  graph: Record<string, unknown>,
  run = runCommandAsync,
) {
  // Let the sandbox report unavailable inputs for each screen on every project.
  const runDir = path.dirname(expansionInput);
  const viewportModels = [
    { width: 390, height: 844, expandedModel: "expanded-model.json" },
    { width: 1440, height: 920, expandedModel: "expanded-model-1440x920.json" },
  ];
  for (const { width, height, expandedModel } of viewportModels) {
    const output = path.join(runDir, "pages-" + expandedModel);
    const timeoutMs = viewportTimeoutMs(keptScreens, true);
    const label = `[pages-demo] expand ${key} ${width}×${height} screens=${keptScreens} execute=true`;
    console.log(`${label} timeoutMs=${timeoutMs}`);
    const started = performance.now();
    const result = await run(
      binary,
      [
        "expand",
        "--all-screens",
        expansionInput,
        "--width",
        String(width),
        "--height",
        String(height),
        "--out",
        output,
        "--scrollbar",
        "overlay",
        "--execute",
        "--execute-timeout-ms",
        String(SCREEN_EXECUTION_MS),
      ],
      { env: { ...process.env, HOME: home, DUI_OFFLINE: "1" }, timeoutMs },
    ).finally(() => {
      console.log(`${label} elapsedMs=${Math.round(performance.now() - started)}`);
    });
    const report = result.status === 0 ? JSON.parse(result.stdout) : undefined;
    if (report?.screens !== keptScreens) {
      throw Error(
        `Failed to expand ${key} at ${width}×${height}: ${result.stderr || result.stdout}`,
      );
    }
    const diagnostics = report.execution;
    if (
      !diagnostics ||
      ![diagnostics.executed, diagnostics.unverified, diagnostics.staticFallback].every(
        (n) => Number.isSafeInteger(n) && n >= 0,
      ) ||
      diagnostics.unverified > diagnostics.executed ||
      diagnostics.executed + diagnostics.staticFallback !== keptScreens
    )
      throw Error("Invalid Pages execution diagnostics for " + key);
    console.log("[pages-demo]", key, width, diagnostics);
    const published = publishModel(
      output,
      path.join(dest, expandedModel),
      home,
      true,
      key === "locale-products",
    );
    if (key === "shadcn-admin") verifyApps(published, expandedModel);
  }
  if (graph.sourceInputs === "source-inputs.json") {
    const read = (file: string) => JSON.parse(fs.readFileSync(file, "utf8"));
    const inputs = read(path.join(runDir, "source-inputs.json"));
    const source = read(expansionInput);
    const variants = stateScreens(
      source.screens,
      read(path.join(dest, "source-inputs.json")),
      inputs,
    );
    for (const { state, screen } of variants) {
      const privateDir = fs.mkdtempSync(path.join(runDir, "state-"));
      fs.copyFileSync(path.join(runDir, "snapshot.json"), path.join(privateDir, "snapshot.json"));
      fs.writeFileSync(
        path.join(privateDir, "source-inputs.json"),
        JSON.stringify({ ...inputs, defaultState: state }),
      );
      const input = path.join(privateDir, "source-model.json");
      fs.writeFileSync(input, JSON.stringify(pruneSourceModelDoc(source, new Set([screen.id]))));
      const digest = createHash("sha256")
        .update(JSON.stringify([state, screen.id]))
        .digest("hex");
      for (const viewport of viewportModels) {
        const { width, height } = viewport;
        const expandedModel = "state-" + width + "-" + digest + ".json";
        const output = path.join(privateDir, expandedModel);
        const result = await run(
          binary,
          [
            "expand",
            "--all-screens",
            input,
            "--width",
            String(width),
            "--height",
            String(height),
            "--out",
            output,
            "--scrollbar",
            "overlay",
            "--execute",
            "--execute-timeout-ms",
            String(SCREEN_EXECUTION_MS),
          ],
          {
            env: { ...process.env, HOME: home, DUI_OFFLINE: "1" },
            timeoutMs: viewportTimeoutMs(1, true),
          },
        );
        const report = result.status === 0 ? JSON.parse(result.stdout) : undefined;
        if (
          report?.screens !== 1 ||
          report.execution?.executed !== 1 ||
          report.execution.staticFallback !== 0
        )
          throw Error("State execution failed for " + key + " " + state);
        verifyStateScreen(screen, read(output));
        publishModel(output, path.join(dest, expandedModel), home, true);
        const entry = viewport as typeof viewport & {
          stateModels?: {
            sha256: string;
            state: string;
            screenId: string;
            expandedModel: string;
          }[];
        };
        const bytes = fs.readFileSync(path.join(dest, expandedModel));
        const sha256 = createHash("sha256").update(bytes).digest("hex");
        verifyStateBytes(
          source.screens.find((s: ModelScreen) => s.id === screen.id),
          bytes,
          sha256,
        );
        (entry.stateModels ??= []).push({ state, screenId: screen.id, expandedModel, sha256 });
      }
    }
  }
  graph.viewportModels = viewportModels;
  graph.expandedModel = viewportModels[0]!.expandedModel;
}

// This capture already contains the bilingual source map. A second map would
// disconnect the captured locale rows from their original screen identities.
export async function exportCapturedModel(
  runDir: string,
  dest: string,
  home: string,
  licenseSourceDir?: string,
) {
  const graph = enrichGraph(runDir);
  const input = path.join(runDir, "source-model.json");
  const model = JSON.parse(fs.readFileSync(input, "utf8")) as SourceModelDoc;
  const count = model.screens?.length ?? 0;
  if (!count) throw Error("Captured model has no screens");
  fs.mkdirSync(dest, { recursive: true });
  await expandViewports(path.basename(dest), input, dest, home, count, graph);
  if (path.basename(dest) === "locale-products") stageProductImages(runDir, dest);
  return exportRunToArchive(runDir, dest, home, licenseSourceDir, graph);
}

async function main() {
  if (!fs.existsSync(binary)) {
    throw new Error(`dui binary not found at ${duiBin} or ${fallbackBin}; build cargo first`);
  }
  const demoDir = path.join(root, "site", "demo");
  const archiveDir = path.join(demoDir, "archive");
  if (
    process.env.DUI_SKIP_TRUNK_BUILD !== "1" ||
    !fs.existsSync(path.join(demoDir, "index.html"))
  ) {
    execFileSync(
      "cargo",
      ["run", "--locked", "-p", "dui-check", "--", "gpui-web-build", "--pages"],
      { cwd: root, stdio: "inherit" },
    );
  }
  fs.mkdirSync(archiveDir, { recursive: true });

  const tmpHome = fs.mkdtempSync(path.join(os.tmpdir(), "dui-pages-demo-"));
  const ossCacheRoot = process.env.OSS_CACHE_DIR || path.join(tmpHome, "oss-repos");
  const filterRaw = process.env.SHOWCASE_PROJECTS?.trim();
  const filterSet = filterRaw ? new Set(filterRaw.split(",").map((s) => s.trim())) : null;
  const runs: Array<Record<string, unknown>> = [];

  try {
    // Map a standalone app so discovery resolves its own dist even from a
    // linked worktree. Keep installed packages outside the mapped source tree.
    const fixture = path.join(root, "adapters/render-gpui/fixtures/workspace");
    const workspace = path.join(tmpHome, "workspace");
    const build = path.join(tmpHome, "workspace-build");
    fs.mkdirSync(workspace);
    fs.mkdirSync(build);
    for (const file of [
      "App.tsx",
      "dui.json",
      "client.tsx",
      "index.html",
      "package.json",
      "package-lock.json",
    ]) {
      fs.copyFileSync(path.join(fixture, file), path.join(build, file));
      fs.copyFileSync(path.join(fixture, file), path.join(workspace, file));
    }
    execFileSync("npm", ["ci", "--ignore-scripts", "--no-audit", "--no-fund"], {
      cwd: build,
      stdio: "inherit",
    });
    execFileSync("npm", ["run", "build"], { cwd: build, stdio: "inherit" });
    fs.renameSync(path.join(build, "dist"), path.join(workspace, "dist"));
    await exportModel("workspace", [workspace, "--entry", "App.tsx"], archiveDir, tmpHome);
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
      const { checkout: repoDir } = JSON.parse(
        showcase(["prepare", "--root", ossCacheRoot, "--checkout", spec.key]),
      ) as { checkout: string };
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
            showcase(["prepare", "--root", ossCacheRoot, "--rebuild", spec.key]);
          }
          await exportModel(spec.key, [repoDir], archiveDir, subHome, {
            maxScreens: spec.archive.maxRoutes ?? 10,
            modelRoutes: spec.archive.modelRoutes,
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
      showcase([
        "canvas",
        "--install",
        path.join(archiveDir, spec.key),
        spec.key,
        path.join(root, "fixtures/showcase", spec.key),
      ]);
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
    const only = filterSet ? ["--only", [...filterSet].join(",")] : [];
    runs.splice(
      0,
      runs.length,
      ...JSON.parse(showcase(["pack", "--install", archiveDir, ...only], JSON.stringify(runs))),
    );

    // Map the site and its baseline and keep an independent capture diff for the inspector.
    {
      console.log("[pages-demo] capturing dui.sh official site (current + baseline diff)...");
      const currentSiteDir = path.join(tmpHome, "site-current");
      fs.cpSync(path.join(root, "site/dist"), currentSiteDir, { recursive: true });
      // Only HTML pages belong to its graph, never notices or images.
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
        throw new Error(
          `Incomplete site capture ${JSON.stringify(stats)}, unverified: ${unverifiedCells(path.join(archiveDir, "dui-site"))}`,
        );
      console.log(
        `[pages-demo] exported dui-site: ${stats.cells} cells (${stats.verified} verified)`,
      );

      // Build a baseline variant of the showcase page (pre-showcase hero + without the project gallery)
      // so visitors can interactively toggle Before / After / Render / Pixel Overlay diff.
      const baselineSiteDir = path.join(tmpHome, "site-baseline");
      fs.cpSync(path.join(root, "site/dist"), baselineSiteDir, { recursive: true });
      fs.writeFileSync(path.join(baselineSiteDir, "dui.json"), profile);
      const baselinePage = path.join(baselineSiteDir, "showcase.html");
      let baseHtml = fs.readFileSync(baselinePage, "utf8");
      baseHtml = baseHtml.replace(
        /<section class="section" id="live-oss-showcase">[\s\S]*?<\/section>/,
        "",
      );
      baseHtml = baseHtml.replace(
        '<h1 data-i18n="heroTitle">Make the code the single source of truth for development and UI.</h1>',
        "<h1>Deterministic UI review from your real compiler.</h1>",
      );
      fs.writeFileSync(baselinePage, baseHtml);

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

    writePublicRuns(archiveDir, runs);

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

if (import.meta.main) await main();
