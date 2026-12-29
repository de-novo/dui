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
  home: string,
  licenseSourceDir?: string,
): { cells: number; verified: number } {
  return JSON.parse(
    showcase(["export-run", runDir, dest, home, ...(licenseSourceDir ? [licenseSourceDir] : [])]),
  );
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
  showcase(["export-mapped-model", key, runDir, archiveDir, home], JSON.stringify(options ?? {}));
}

// Retain the import used by the HTML fixture until its Rust migration (#2591).
export async function exportCapturedModel(
  runDir: string,
  dest: string,
  home: string,
  licenseSourceDir?: string,
): Promise<{ cells: number; verified: number }> {
  return JSON.parse(
    showcase([
      "export-captured-model",
      runDir,
      dest,
      home,
      ...(licenseSourceDir ? [licenseSourceDir] : []),
    ]),
  );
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

    showcase(["export-runs", archiveDir], JSON.stringify(runs));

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
