/** Pinned inputs for explicit demo generation. Verification never installs or runs project code. */
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { parseArgs } from "node:util";

export interface ShowcaseProject {
  key: string;
  name: string;
  project: string;
  repo: string;
  commit: string;
  license: "MIT";
  licenseFile: string;
  licenseSha256: string;
  stack: string;
  subdir: string;
  kind: "static" | "vite-preview" | "next-start";
  staticSubdir: string;
  port: number;
  route: string;
  chartCount?: number;
  localStorage?: Record<string, string>;
  install: string[];
  build: string[][];
  buildEnv?: Record<string, string>;
  canvasSha256?: string;
  archive?: {
    kind: "static-build" | "vite-preview" | "next-dev";
    maxRoutes: number;
    modelRoutes?: string[];
    startPath?: string;
  };
}

function validRoute(route: string) {
  return typeof route === "string" && /^\/(?!\/)/.test(route) && !/[\\\s]/.test(route);
}

function relative(value: string) {
  return (
    value === "." ||
    (typeof value === "string" &&
      value.split("/").every((part) => /^[\w.-]+$/.test(part) && part !== "." && part !== ".."))
  );
}

export function validateProjects(entries: ShowcaseProject[]) {
  if (!Array.isArray(entries) || !entries.length) throw new Error("Missing showcase projects");
  const keys = new Set<string>();
  const ports = new Set<number>();
  for (const p of entries) {
    if (
      typeof p.key !== "string" ||
      !/^[a-z0-9][a-z0-9-]*$/.test(p.key) ||
      keys.has(p.key) ||
      !Number.isInteger(p.port) ||
      p.port < 1024 ||
      p.port > 65535 ||
      ports.has(p.port) ||
      typeof p.name !== "string" ||
      !p.name.trim() ||
      typeof p.stack !== "string" ||
      !p.stack.trim() ||
      !/^[\w-]+\/[\w.-]+$/.test(p.project) ||
      p.repo !== `https://github.com/${p.project}.git` ||
      !/^[a-f0-9]{40}$/.test(p.commit) ||
      p.license !== "MIT" ||
      !/^licen[sc]e(?:\.[a-z]+)?$/i.test(p.licenseFile) ||
      !/^[a-f0-9]{64}$/.test(p.licenseSha256) ||
      !relative(p.subdir) ||
      !relative(p.staticSubdir) ||
      p.staticSubdir === "." ||
      !["static", "vite-preview", "next-start"].includes(p.kind) ||
      !validRoute(p.route) ||
      (p.chartCount !== undefined &&
        (!Number.isInteger(p.chartCount) ||
          p.chartCount < 1 ||
          p.chartCount > 8 ||
          p.archive ||
          p.canvasSha256)) ||
      (p.localStorage !== undefined &&
        !Object.values(p.localStorage).every((v) => typeof v === "string")) ||
      (p.buildEnv !== undefined &&
        !Object.entries(p.buildEnv).every(
          ([key, value]) =>
            (key === "NODE_ENV" || /^VITE_[A-Z0-9_]+$/.test(key)) && typeof value === "string",
        )) ||
      (p.canvasSha256 !== undefined &&
        (!/^[a-f0-9]{64}$/.test(p.canvasSha256) ||
          p.archive !== undefined ||
          p.kind !== "static" ||
          p.route !== "/" ||
          p.localStorage !== undefined)) ||
      (p.archive !== undefined &&
        (!["static-build", "vite-preview", "next-dev"].includes(p.archive.kind) ||
          !Number.isInteger(p.archive.maxRoutes) ||
          p.archive.maxRoutes < 1 ||
          (p.archive.modelRoutes !== undefined &&
            (!Array.isArray(p.archive.modelRoutes) ||
              p.archive.modelRoutes.length !== p.archive.maxRoutes ||
              !p.archive.modelRoutes.every(validRoute) ||
              new Set(p.archive.modelRoutes).size !== p.archive.maxRoutes)) ||
          (p.archive.startPath !== undefined && !validRoute(p.archive.startPath)))) ||
      !Array.isArray(p.build) ||
      !p.build.length ||
      ![p.install, ...p.build].every(
        (command) =>
          Array.isArray(command) &&
          ["node", "npm", "pnpm", "yarn"].includes(command[0]) &&
          command.every((arg) => typeof arg === "string" && arg.length),
      )
    )
      throw new Error(`Invalid or duplicate showcase project: ${p.key}`);
    keys.add(p.key);
    ports.add(p.port);
  }
  return entries;
}

export const projects = validateProjects(
  JSON.parse(fs.readFileSync(new URL("./showcase-projects.json", import.meta.url), "utf8"))
    .projects,
);

export const comparisonProjects = projects.filter((p) => !p.canvasSha256);

function git(cwd: string, ...args: string[]) {
  return execFileSync("git", ["--no-optional-locks", ...args], {
    cwd,
    encoding: "utf8",
    maxBuffer: 32 * 1024 * 1024,
  });
}

// Reject a symlink in any intermediate directory, including monorepo app roots.
function directory(root: string, relativePath: string) {
  const dir = path.join(root, relativePath);
  if (
    !relative(relativePath) ||
    fs.realpathSync(dir) !== path.join(fs.realpathSync(root), relativePath) ||
    !fs.statSync(dir).isDirectory()
  ) {
    throw new Error(`Invalid showcase directory: ${relativePath}`);
  }
  return dir;
}

function sha256(bytes: Buffer | string) {
  return createHash("sha256").update(bytes).digest("hex");
}

function checkSource(spec: ShowcaseProject, dir: string) {
  if (path.resolve(git(dir, "rev-parse", "--show-toplevel").trim()) !== fs.realpathSync(dir)) {
    throw new Error(`${spec.key}: expected a Git checkout root`);
  }
  if (
    git(dir, "rev-parse", "HEAD").trim() !== spec.commit ||
    git(dir, "remote", "get-url", "origin").trim() !== spec.repo
  ) {
    throw new Error(`${spec.key}: repository or revision does not match pin`);
  }
  const file = path.join(dir, spec.licenseFile);
  if (
    !fs.existsSync(file) ||
    !fs.lstatSync(file).isFile() ||
    sha256(fs.readFileSync(file)) !== spec.licenseSha256 ||
    !/\bMIT License\b/i.test(fs.readFileSync(file, "utf8"))
  ) {
    throw new Error(`${spec.key}: missing or changed MIT license`);
  }
  const changed = git(
    dir,
    "diff",
    "--no-ext-diff",
    "--no-textconv",
    "--name-only",
    "-z",
    "HEAD",
    "--",
  );
  const trackedChanges = changed.split("\0").filter(Boolean).length;
  const trackedDiffSha256 = trackedChanges
    ? sha256(git(dir, "diff", "--no-ext-diff", "--no-textconv", "--binary", "HEAD", "--"))
    : null;
  return { trackedChanges, trackedDiffSha256 };
}

/** Hash the complete build, including assets outside the output served by preview servers.
 * File identities are portable across checkouts. Ignore only transient Next server state. */
export function buildDigest(spec: ShowcaseProject, projectRoot: string): string {
  directory(projectRoot, spec.staticSubdir);
  const hash = createHash("sha256");
  function visit(rel: string) {
    const absolute = path.join(projectRoot, rel);
    const info = fs.lstatSync(absolute);
    if (info.isDirectory()) {
      for (const entry of fs.readdirSync(absolute).sort()) {
        const child = rel + "/" + entry;
        if (
          spec.kind === "next-start" &&
          ["dev", "cache", "trace", "trace-build", "server/route-cache"].some(
            (name) => child === spec.staticSubdir + "/" + name,
          )
        )
          continue;
        visit(child);
      }
    } else if (info.isFile()) {
      hash.update(JSON.stringify([rel, sha256(fs.readFileSync(absolute))]) + "\n");
    } else throw new Error(`${spec.key}: unsupported link or special file in build: ${rel}`);
  }
  visit(spec.staticSubdir);
  const extra =
    spec.kind === "next-start" ? "public" : spec.kind === "vite-preview" ? "static" : undefined;
  if (extra && fs.existsSync(path.join(projectRoot, extra))) visit(extra);
  return hash.digest("hex");
}

export function verifyProject(spec: ShowcaseProject, checkoutDir: string) {
  const source = checkSource(spec, checkoutDir);
  const projectRoot = directory(checkoutDir, spec.subdir);
  const buildRoot = directory(projectRoot, spec.staticSubdir);
  const expected =
    spec.kind === "next-start"
      ? ["BUILD_ID", "static", "server"]
      : spec.kind === "vite-preview"
        ? ["client", "server"]
        : ["index.html"];
  for (const rel of expected) {
    const leaf = path.join(buildRoot, rel);
    const expectFile = rel === "index.html" || rel === "BUILD_ID";
    if (
      !fs.existsSync(leaf) ||
      (expectFile
        ? !fs.lstatSync(leaf).isFile() || fs.statSync(leaf).size === 0
        : !fs.lstatSync(leaf).isDirectory() || !fs.readdirSync(leaf).length)
    )
      throw new Error(`${spec.key}: incomplete build, missing ${rel}`);
  }
  return {
    checkoutDir,
    projectRoot,
    buildRoot,
    buildDigest: buildDigest(spec, projectRoot),
    ...source,
  };
}

/** Only run explicitly in a disposable build directory. No shell or branch tip is used. */
export function checkoutProject(spec: ShowcaseProject, cacheRoot: string): string {
  validateProjects([spec]);
  const checkoutDir = path.resolve(cacheRoot, spec.key);
  if (!fs.existsSync(checkoutDir)) {
    fs.mkdirSync(checkoutDir, { recursive: true });
    git(checkoutDir, "init", "--quiet");
    git(checkoutDir, "remote", "add", "origin", spec.repo);
    git(checkoutDir, "fetch", "--depth=1", "origin", spec.commit);
    git(checkoutDir, "checkout", "--quiet", "--detach", spec.commit);
  }
  if (
    checkSource(spec, checkoutDir).trackedChanges ||
    git(checkoutDir, "ls-files", "--others", "--exclude-standard").trim()
  ) {
    throw new Error(`${spec.key}: prepare requires an unmodified checkout`);
  }
  directory(checkoutDir, spec.subdir);
  return checkoutDir;
}

function runStep(checkoutDir: string, [bin, ...args]: string[], env?: Record<string, string>) {
  execFileSync(bin, args, {
    cwd: checkoutDir,
    stdio: ["ignore", "inherit", "inherit"],
    env: { ...process.env, CI: "true", BROWSER: "none", NEXT_TELEMETRY_DISABLED: "1", ...env },
  });
}

// checkoutProject establishes revision, license and source cleanliness before install.
export function installProject(spec: ShowcaseProject, checkoutDir: string): void {
  const modules = path.join(checkoutDir, "node_modules");
  if (fs.existsSync(modules)) {
    directory(checkoutDir, "node_modules");
    if (fs.readdirSync(modules).length) return;
  }
  runStep(checkoutDir, spec.install);
}

export function buildProject(spec: ShowcaseProject, checkoutDir: string): void {
  for (const command of spec.build) runStep(checkoutDir, command, spec.buildEnv);
}

export function prepareProject(spec: ShowcaseProject, cacheRoot: string) {
  const checkoutDir = checkoutProject(spec, cacheRoot);
  installProject(spec, checkoutDir);
  buildProject(spec, checkoutDir);
  return verifyProject(spec, checkoutDir);
}

if (import.meta.main) {
  const { values, positionals } = parseArgs({
    options: {
      root: { type: "string" },
      "verify-only": { type: "boolean" },
      build: { type: "boolean" },
    },
    allowPositionals: true,
  });
  if (!values.root || Boolean(values.build) === Boolean(values["verify-only"]))
    throw new Error(
      "Usage: node scripts/prepare-showcase.mts --root DIR (--verify-only | --build) [PROJECT ...]",
    );
  const selected = positionals.length
    ? positionals.map((key) => {
        const spec = projects.find((p) => p.key === key);
        if (!spec) throw new Error(`Unknown showcase project: ${key}`);
        return spec;
      })
    : projects;
  for (const p of selected) {
    const { buildDigest, trackedChanges, trackedDiffSha256 } = values.build
      ? prepareProject(p, values.root)
      : verifyProject(p, path.resolve(values.root, p.key));
    console.log(
      JSON.stringify({
        key: p.key,
        commit: p.commit,
        buildDigest,
        trackedChanges,
        trackedDiffSha256,
      }),
    );
  }
}
