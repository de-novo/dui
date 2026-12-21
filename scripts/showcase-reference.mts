/** Explicitly capture the original built application. This never runs from the viewer or dui map. */
import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { createServer } from "node:net";
import path from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { parseArgs } from "node:util";
import {
  applyChromeDeterminism,
  type ChromeReferenceDeterminism,
} from "./chrome-reference-determinism.mts";
import { withChromiumPage, type ChromiumPage } from "./chromium-page.mts";
import {
  comparisonProjects as projects,
  type ShowcaseProject,
  verifyProject,
} from "./prepare-showcase.mts";

const { extensions } = JSON.parse(
  fs.readFileSync(new URL("../rules/served-content-types.v1.json", import.meta.url), "utf8"),
) as { extensions: Record<string, string> };
const digest = (data: Buffer) => createHash("sha256").update(data).digest("hex");
const viewports = [
  [390, 844],
  [1440, 920],
] as const;
type Build = ReturnType<typeof verifyProject>;

function fileIn(directory: string, relative: string): string | undefined {
  if (!fs.existsSync(directory)) return;
  const root = fs.realpathSync(directory);
  const candidate = path.resolve(root, relative);
  if (!candidate.startsWith(root + path.sep) || !fs.existsSync(candidate)) return;
  const real = fs.realpathSync(candidate);
  if (real.startsWith(root + path.sep) && fs.statSync(real).isFile()) return real;
}

// Only the requested document gets SPA fallback. Missing scripts and images must fail.
function documentFile(root: string, url: URL): string {
  const name = decodeURIComponent(url.pathname).replace(/^\/+/, "");
  for (const rel of [name, name + ".html", path.join(name, "index.html"), "index.html"]) {
    const file = fileIn(root, rel);
    if (file && file.endsWith(".html")) return file;
  }
  throw new Error("No built document for route");
}

// Freeze one production response for both widths. Never start a dev server or install packages.
async function initialHtml(project: ShowcaseProject, build: Build, url: URL) {
  if (project.kind === "static") return fs.readFileSync(documentFile(build.buildRoot, url));
  // A live server can regenerate this page with data from the network. Use exactly
  // the prerendered document shipped in the pinned build, including its hydration data.
  if (project.kind === "next-start") {
    const route = decodeURIComponent(url.pathname).replace(/^\/+|\/+$/g, "") || "index";
    const file = fileIn(path.join(build.buildRoot, "server/app"), route + ".html");
    if (!file) throw new Error("No prerendered document for route");
    return fs.readFileSync(file);
  }
  const probe = createServer();
  await new Promise<void>((resolve, reject) => {
    probe.once("error", reject);
    probe.listen(project.port, "127.0.0.1", () => probe.close(() => resolve()));
  });
  const bin = path.join(build.projectRoot, "node_modules/.bin/vite");
  fs.accessSync(bin, fs.constants.X_OK);
  const child = spawn(
    bin,
    ["preview", "--host", url.hostname, "--port", url.port, "--strictPort"],
    {
      cwd: build.projectRoot,
      stdio: "ignore",
      detached: true,
      env: { PATH: process.env.PATH, NODE_ENV: "production" },
    },
  );
  try {
    const deadline = Date.now() + 30_000;
    while (Date.now() < deadline && child.exitCode === null) {
      const response = await fetch(url, {
        redirect: "manual",
        signal: AbortSignal.timeout(10000),
      }).catch(() => undefined);
      if (!response) {
        await delay(250);
        continue;
      }
      if (!response.ok || !response.headers.get("content-type")?.includes("text/html")) {
        throw new Error("Production route did not return HTML");
      }
      return Buffer.from(await response.arrayBuffer());
    }
    throw new Error("Production server not ready");
  } finally {
    if (child.pid) {
      try {
        process.kill(-child.pid, "SIGTERM");
      } catch {
        /* already exited */
      }
    }
  }
}

function serveBuild(
  page: ChromiumPage,
  url: URL,
  project: ShowcaseProject,
  build: Build,
  html: Buffer,
) {
  const document = new URL(url);
  document.hash = "";
  let served = false;
  const roots: [string, string][] =
    project.kind === "next-start"
      ? [
          ["/_next/static/", path.join(build.buildRoot, "static")],
          ["/", path.join(build.projectRoot, "public")],
        ]
      : [
          [
            "/",
            project.kind === "vite-preview"
              ? path.join(build.buildRoot, "client")
              : build.buildRoot,
          ],
        ];
  // Each request/response pair temporarily registers a CDP listener. Bound concurrent
  // responses even when the original document preloads dozens of chunks.
  let pending = Promise.resolve();
  page.ws.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data));
    if (message.method !== "Fetch.requestPaused") return;
    pending = pending.then(async () => {
      const { requestId, request, resourceType } = message.params;
      const respond = (body: Buffer, mime: string) =>
        page
          .call("Fetch.fulfillRequest", {
            requestId,
            responseCode: 200,
            responseHeaders: [{ name: "Content-Type", value: mime }],
            body: body.toString("base64"),
          })
          .catch(() => {});
      try {
        const target = new URL(request.url);
        if (request.method === "GET" && target.origin === url.origin) {
          if (!served && resourceType === "Document" && target.href === document.href) {
            served = true;
            await respond(html, extensions[".html"]);
            return;
          }
          for (const [prefix, root] of roots) {
            if (!target.pathname.startsWith(prefix)) continue;
            const file = fileIn(root, decodeURIComponent(target.pathname.slice(prefix.length)));
            if (file) {
              await respond(
                fs.readFileSync(file),
                extensions[path.extname(file).toLowerCase()] ?? "application/octet-stream",
              );
              return;
            }
          }
        }
      } catch {
        /* refuse malformed URLs */
      }
      await page
        .call("Fetch.failRequest", { requestId, errorReason: "BlockedByClient" })
        .catch(() => {});
    });
  });
  return page.call("Fetch.enable", { patterns: [{ urlPattern: "*" }] });
}

// Runs in the isolated page. Only counts and the route leave the browser.
function measureViewport(chartCount?: number) {
  if (document.readyState !== "complete" || document.fonts.status !== "loaded") return null;
  if (chartCount) {
    const charts = document.body.querySelectorAll("canvas");
    if (charts.length !== chartCount) return null;
    const chart = charts[0];
    const rect = chart.getBoundingClientRect();
    if (!rect.width || !rect.height) return null;
    if (rect.top < 0 || rect.bottom > innerHeight) {
      chart.scrollIntoView({ block: "center", behavior: "instant" });
      return null;
    }
  }
  const elements = Array.from(document.body.querySelectorAll("*"));
  const visible = elements.filter((el) => {
    const r = el.getBoundingClientRect();
    return (
      r.width > 0 &&
      r.height > 0 &&
      r.left < innerWidth &&
      r.top < innerHeight &&
      r.right > 0 &&
      r.bottom > 0 &&
      el.checkVisibility({ opacityProperty: true, visibilityProperty: true })
    );
  });
  // A spinner can conceal an already-mounted app without changing the DOM count.
  for (const el of visible) {
    const rect = el.getBoundingClientRect();
    if (
      rect.width < innerWidth ||
      rect.height < innerHeight ||
      getComputedStyle(el).position !== "fixed"
    )
      continue;
    if (el.matches("[aria-busy=true], [role=progressbar]")) return null;
    if (!el.textContent?.trim() && el.querySelector("progress, [role=progressbar], svg animate"))
      return null;
  }
  return {
    href: location.href,
    nodes: elements.length,
    visible: visible.length,
    text: document.body.innerText.trim().length,
    broken: visible.filter((el) => el instanceof HTMLImageElement && !el.naturalWidth).length,
  };
}

async function capture(
  project: ShowcaseProject,
  build: Build,
  url: URL,
  html: Buffer,
  width: number,
  height: number,
) {
  return withChromiumPage(async (page) => {
    // Bound CDP work as well as the number of samples. A blocked main thread
    // cannot answer Runtime.evaluate or finish navigation.
    const call: ChromiumPage["call"] = async (method, params) => {
      const timeout = AbortSignal.timeout(15_000);
      const abort = new Promise<never>((_, reject) => {
        timeout.onabort = () => reject(new Error("Chrome request timed out"));
      });
      try {
        return await Promise.race([page.call(method, params), abort]);
      } finally {
        timeout.onabort = null;
      }
    };
    await call("Emulation.setDeviceMetricsOverride", {
      width,
      height,
      mobile: false,
      deviceScaleFactor: 1,
    });
    const preOverrideLanguage = (
      (await call("Runtime.evaluate", {
        returnByValue: true,
        expression: "navigator.language",
      })) as { result?: { value?: unknown } }
    ).result?.value;
    const determinism: ChromeReferenceDeterminism = await applyChromeDeterminism(
      { call },
      {
        locale: "en-US",
        uiLanguage: typeof preOverrideLanguage === "string" ? preOverrideLanguage : undefined,
      },
    );
    await call("Emulation.setEmulatedMedia", {
      features: [
        { name: "prefers-color-scheme", value: "light" },
        { name: "prefers-reduced-motion", value: "reduce" },
      ],
    });
    await serveBuild(page, url, project, build, html);
    const navigation = await call("Page.navigate", { url: url.href });
    if (navigation.errorText) throw new Error("Chrome navigation failed");
    const measure = async () => {
      const answer = await call("Runtime.evaluate", {
        returnByValue: true,
        expression: `(${measureViewport.toString()})(${project.chartCount ?? 0})`,
      });
      return (answer.result as { value?: ReturnType<typeof measureViewport> }).value;
    };
    let last = "",
      stable = 0;
    for (let i = 0; i < 50; i++) {
      await delay(250);
      const m = await measure();
      const sample = JSON.stringify(m);
      stable = sample === last ? stable + 1 : 0;
      last = sample;
      if (!m || stable < 4 || m.nodes < 10 || m.visible < 3 || m.text === 0) continue;
      if (m.href !== url.href) throw new Error("Original route redirected");
      if (m.broken) throw new Error("Original viewport has missing images");
      const png = Buffer.from(
        String(
          (await call("Page.captureScreenshot", { format: "png", captureBeyondViewport: false }))
            .data,
        ),
        "base64",
      );
      if (png.readUInt32BE(16) !== width || png.readUInt32BE(20) !== height)
        throw new Error("Viewport mismatch");
      if (JSON.stringify(await measure()) !== sample) continue;
      return { png, nodes: m.nodes, visible: m.visible, determinism };
    }
    throw new Error("Original viewport empty or unsettled");
  });
}

const { values } = parseArgs({
  options: {
    projects: { type: "string" },
    out: { type: "string" },
    only: { type: "string" },
    capture: { type: "boolean" },
  },
});
if (!values.capture || !values.projects || !values.out)
  throw new Error("Use --capture --projects DIR --out DIR [--only key1,key2]");
const selected = values.only?.split(",") ?? projects.map((p) => p.key);
for (const key of selected) {
  const project = projects.find((p) => p.key === key);
  if (!project) throw new Error("Unknown project " + key);
  if (Object.keys(project.localStorage ?? {}).length)
    throw new Error("Unsupported initial state: " + key);
  const build = verifyProject(project, path.resolve(values.projects, key));
  const url = new URL(project.route, `http://127.0.0.1:${project.port}`);
  const target = path.resolve(values.out, key);
  fs.mkdirSync(target, { recursive: true });
  if (fs.realpathSync(target) === fs.realpathSync(build.checkoutDir))
    throw new Error("Choose a separate output directory");
  // A failed refresh must not leave usable evidence from a previous attempt.
  for (const [width] of viewports) {
    fs.rmSync(path.join(target, String(width), "result.json"), { force: true });
  }
  const html = await initialHtml(project, build, url);
  fs.writeFileSync(path.join(target, "initial.html"), html);
  for (const [width, height] of viewports) {
    const directory = path.join(target, String(width));
    fs.mkdirSync(directory, { recursive: true });
    const base = {
      key,
      commit: project.commit,
      route: project.route,
      width,
      height,
      buildSha256: build.buildDigest,
      initialHtmlSha256: digest(html),
      colorScheme: "light",
      locale: "en-US",
      reducedMotion: true,
    };
    const file = path.join(directory, "original.png");
    fs.rmSync(file, { force: true });
    let result;
    try {
      const { png, nodes, visible, determinism } = await capture(
        project,
        build,
        url,
        html,
        width,
        height,
      );
      fs.writeFileSync(file, png);
      result = {
        ...base,
        determinism,
        status: "captured",
        nodes,
        visible,
        imageSha256: digest(png),
      };
    } catch (error) {
      const reason = error instanceof Error ? error.message : "Capture failed";
      console.error(key, width, reason);
      result = {
        ...base,
        status: "unavailable",
        nodes: 0,
        visible: 0,
        reason: "Could not verify the original viewport",
      };
      process.exitCode = 1;
    }
    fs.writeFileSync(path.join(directory, "result.json"), JSON.stringify(result, null, 2) + "\n");
    console.log(key, width, result.status, result.nodes, result.visible);
  }
}
