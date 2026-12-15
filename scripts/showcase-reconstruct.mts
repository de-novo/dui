/**
 * Explicit two-stage export. Only render-model consumes the expanded document to
 * print it to PNG. The source app is never loaded in Chrome by this program.
 */
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { parseArgs } from "node:util";
import {
  comparisonProjects as projects,
  type ShowcaseProject,
  verifyProject,
} from "./prepare-showcase.mts";

const dist = path.resolve(import.meta.dirname, "../adapters/render-web/dist");
const dui = path.resolve(process.env.DUI_BIN || "target/release/dui");
const viewports = [
  [390, 844],
  [1440, 920],
] as const;
const hash = (data: Buffer | string) => createHash("sha256").update(data).digest("hex");
const fileHash = (file: string) => hash(fs.readFileSync(file));
type Build = ReturnType<typeof verifyProject>;
interface Screen {
  route?: string;
  component: string;
}
interface Model {
  screens: Screen[];
  components: { slots?: unknown[] }[];
  files: unknown[];
  executedDocument?: { url?: string };
}
interface Box {
  visible: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  unresolved?: string;
  rendererPlaceholder?: boolean;
}
interface Execution {
  status: string;
  reason?: string;
  verification?: { status: string; reason: string };
  evidence?: {
    layoutBridge?: { rounds: { measurementReads?: { nonFiniteAnswers?: { count: number } } }[] };
  };
}

function command(binary: string, args: string[], home: string) {
  return execFileSync(binary, args, {
    env: { ...process.env, HOME: home, DUI_OFFLINE: "1", RUST_MIN_STACK: "536870912" },
    timeout: 900_000,
    maxBuffer: 96 * 1024 * 1024,
    encoding: "utf8",
  });
}

function mapProject(project: string, home: string) {
  const report = JSON.parse(command(dui, ["map", project], home));
  if (report.browser !== null) throw new Error("Unexpected browser on the default map path");
  const modelPath = path.join(report.output, "source-model.json");
  const model: Model = JSON.parse(fs.readFileSync(modelPath, "utf8"));
  return {
    modelPath,
    screens: model.screens,
    source: {
      sourceComponents: model.components.length,
      sourceScreens: model.screens.length,
      sourceSlots: model.components.reduce((n, c) => n + (c.slots?.length ?? 0), 0),
      sourceFiles: model.files.length,
    },
  };
}

// A single-document SPA may serve its built index at a route that has no
// framework screen. Map exactly the verified response at its requested path.
// The inventory index is only an offline discovery link. It is never served,
// rendered, or counted as part of the project. All assets use the real build.
function documentInventory(
  spec: ShowcaseProject,
  build: Build,
  map: ReturnType<typeof mapProject>,
  html: string,
  home: string,
) {
  const route = spec.route;
  if (
    spec.kind !== "static" ||
    html !== path.join(build.buildRoot, "index.html") ||
    !/^\/[a-zA-Z0-9_-]+(?:\/[a-zA-Z0-9_-]+)*$/.test(route) ||
    map.screens.length !== 1 ||
    map.screens[0].route !== "/" ||
    map.screens[0].component !== "index.html#document"
  )
    return;
  const inventory = path.join(home, "documents");
  const file = path.join(inventory, route.slice(1), "index.html");
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.copyFileSync(html, file);
  fs.writeFileSync(
    path.join(inventory, "index.html"),
    `<!doctype html><html><head><title>Document index</title></head><body><a href="${route}/">${route}</a></body></html>`,
  );
  return { map: mapProject(inventory, home), html: file };
}

function reconstruct(
  spec: ShowcaseProject,
  build: Build,
  map: ReturnType<typeof mapProject>,
  html: string,
  home: string,
  dir: string,
  width: number,
  height: number,
  documentOnly: boolean,
) {
  const url = new URL(spec.route, `http://127.0.0.1:${spec.port}`);
  const route = url.hash.startsWith("#/") ? url.hash.slice(1) : url.pathname;
  const matches = map.screens.filter((s) => s.route === (documentOnly ? route + "/" : route));
  const unavailable = {
    status: "unrenderable",
    mode: "none",
    nodes: 0,
    visible: 0,
    placeholders: 0,
    unresolved: 0,
    unknownLayoutReads: 0,
  };
  if (matches.length !== 1)
    return { ...unavailable, reason: matches.length ? "ambiguous-route" : "unmapped-route" };
  const component = matches[0].component;
  const work = fs.mkdtempSync(path.join(home, "expand-"));
  const expanded = path.join(work, "expanded.json");
  const target = path.join(work, "dui.png");
  const boxesFile = path.join(work, "boxes.json");
  const args = [
    "expand",
    map.modelPath,
    "--component",
    component,
    "--width",
    String(width),
    "--height",
    String(height),
    "--language",
    "en-US",
    "--media-env",
    "prefers-reduced-motion=reduce",
    "--execute",
    ...(spec.chartCount ? ["--execute-canvas-frame", "--execute-virtual-clock"] : []),
    "--execute-route",
    route,
    "--execute-base-url",
    url.href,
    "--out",
    expanded,
  ];
  const inputs = path.join(path.dirname(map.modelPath), "source-inputs.json");
  if (fs.existsSync(inputs)) args.push("--inputs", inputs);
  // Server apps can emit their own client root and route shell in the map.
  if (spec.kind === "next-start") {
    const state = JSON.parse(fs.readFileSync(inputs, "utf8"));
    const shell = state.states[state.defaultState]?.execution?.routeShells?.[route];
    const archive = path.dirname(map.modelPath);
    const staged = path.resolve(archive, shell?.html ?? ".");
    if (
      !shell?.routeShell ||
      !staged.startsWith(archive + path.sep) ||
      fileHash(staged) !== fileHash(html)
    )
      throw new Error("Mapped route shell does not match original HTML");
  } else {
    const root =
      spec.kind === "vite-preview" ? path.join(build.buildRoot, "client") : build.buildRoot;
    args.push("--execute-root", root, "--execute-html", html);
  }
  try {
    const execution: Execution = JSON.parse(command(dui, args, home)).execution;
    const model: Model = JSON.parse(fs.readFileSync(expanded, "utf8"));
    const executed = execution.status === "executed";
    const mode = executed ? "execute" : "static";
    const reads =
      execution.evidence?.layoutBridge?.rounds.at(-1)?.measurementReads?.nonFiniteAnswers?.count ??
      0;
    const modelSha256 = fileHash(expanded);
    const details = { component, mode, modelSha256, unknownLayoutReads: reads };
    if (documentOnly && !executed)
      return { ...unavailable, ...details, reason: "document-execution-failed" };
    if (executed && model.executedDocument?.url !== url.href)
      return { ...unavailable, ...details, reason: "route-mismatch" };
    if (!executed && execution.status !== "execution-failed")
      return { ...unavailable, ...details, reason: "execution-unavailable" };
    if (!executed) console.warn(spec.key, width, execution.reason);
    command(
      process.execPath,
      [
        path.join(dist, "render-model.js"),
        "--model",
        expanded,
        "--component",
        component,
        "--width",
        String(width),
        "--height",
        String(height),
        "--media-color-scheme",
        "light",
        ...(spec.chartCount ? ["--require-charts", String(spec.chartCount)] : []),
        "--no-unresolved-labels",
        "--out",
        target,
        "--boxes-out",
        boxesFile,
      ],
      home,
    );
    const png = fs.readFileSync(target);
    if (png.readUInt32BE(16) !== width || png.readUInt32BE(20) !== height)
      throw new Error("Unexpected output size");
    const boxes: Box[] = JSON.parse(fs.readFileSync(boxesFile, "utf8"));
    const visible = boxes.filter(
      (b) =>
        b.visible &&
        !b.rendererPlaceholder &&
        b.x < width &&
        b.y < height &&
        b.x + b.width > 0 &&
        b.y + b.height > 0,
    ).length;
    const stats = {
      ...details,
      nodes: boxes.length,
      visible,
      unresolved: boxes.filter((b) => b.unresolved).length,
      placeholders: boxes.filter((b) => b.rendererPlaceholder).length,
    };
    if (visible < 2) return { ...unavailable, ...stats, reason: "empty-reconstruction" };
    fs.copyFileSync(boxesFile, path.join(dir, "boxes.json"));
    fs.writeFileSync(path.join(dir, "dui.png"), png);
    return {
      ...stats,
      status: "rendered",
      imageSha256: hash(png),
      reason: !executed ? "static-fallback" : execution.verification?.reason,
    };
  } finally {
    fs.rmSync(work, { recursive: true, force: true });
  }
}

const { values } = parseArgs({
  options: {
    capture: { type: "boolean" },
    projects: { type: "string" },
    reference: { type: "string" },
    out: { type: "string" },
    only: { type: "string" },
  },
});
if (!values.capture || !values.projects || !values.reference || !values.out)
  throw new Error("Use --capture --projects DIR --reference DIR --out DIR [--only key1,key2]");
const duiVersion = JSON.parse(execFileSync(dui, ["--version"], { encoding: "utf8" })).version;
const rendererSha256 = hash(
  JSON.stringify(
    fs
      .readdirSync(dist)
      .filter((name) => name.endsWith(".js"))
      .sort()
      .map((name) => [name, fileHash(path.join(dist, name))]),
  ),
);
for (const key of values.only?.split(",") ?? projects.map((p) => p.key)) {
  const spec = projects.find((p) => p.key === key);
  if (!spec) throw new Error("Unknown project " + key);
  if (Object.keys(spec.localStorage ?? {}).length)
    throw new Error("Unsupported initial state: " + key);
  const build = verifyProject(spec, path.resolve(values.projects, key));
  const referenceHtml = path.resolve(values.reference, key, "initial.html");
  const initialHtmlSha256 = fileHash(referenceHtml);
  // Keep document identity under the real served root. An identical copy outside
  // the build cannot establish that this is the mapped HTML entry.
  const route = new URL(spec.route, "http://localhost").pathname.replace(/^\/+/, "");
  const html =
    spec.kind === "static"
      ? [route, route + ".html", path.join(route, "index.html"), "index.html"]
          .map((name) => path.join(build.buildRoot, name))
          .find(
            (file) => file.endsWith(".html") && fs.existsSync(file) && fs.statSync(file).isFile(),
          )
      : referenceHtml;
  if (!html || fileHash(html) !== initialHtmlSha256)
    throw new Error("Initial document mismatch: " + key);
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "dui-reconstruct-"));
  try {
    const map = mapProject(build.projectRoot, home);
    const document = documentInventory(spec, build, map, html, home);
    for (const [width, height] of viewports) {
      const reference = JSON.parse(
        fs.readFileSync(path.resolve(values.reference, key, String(width), "result.json"), "utf8"),
      );
      if (
        reference.route !== spec.route ||
        reference.width !== width ||
        reference.height !== height ||
        reference.key !== key ||
        reference.commit !== spec.commit ||
        reference.initialHtmlSha256 !== initialHtmlSha256 ||
        reference.buildSha256 !== build.buildDigest ||
        reference.locale !== "en-US" ||
        reference.colorScheme !== "light" ||
        reference.reducedMotion !== true ||
        reference.status !== "captured"
      )
        throw new Error("Unmatched original document: " + key);
      const dir = path.resolve(values.out, key, String(width));
      fs.mkdirSync(dir, { recursive: true });
      for (const name of ["result.json", "dui.png", "boxes.json"])
        fs.rmSync(path.join(dir, name), { force: true });
      const base = {
        key,
        commit: spec.commit,
        route: spec.route,
        width,
        height,
        buildSha256: build.buildDigest,
        initialHtmlSha256,
        duiVersion,
        rendererSha256,
        locale: "en-US",
        colorScheme: "light",
        reducedMotion: true,
        ...map.source,
        source: document ? "served-document" : "project-map",
      };
      const result = {
        ...base,
        ...reconstruct(
          spec,
          build,
          document?.map ?? map,
          document?.html ?? html,
          home,
          dir,
          width,
          height,
          !!document,
        ),
      };
      fs.writeFileSync(path.join(dir, "result.json"), JSON.stringify(result, null, 2) + "\n");
      console.log(
        key,
        width,
        result.mode,
        result.status,
        result.reason ?? "",
        result.nodes,
        result.visible,
      );
    }
  } finally {
    fs.rmSync(home, { recursive: true, force: true });
  }
}
