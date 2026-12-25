// Leaving with step C: Node's POSIX path functions, with Node's rules for `.`, `..` and slashes.
import { withAbsent } from "./host.cts";
const process: typeof import("./process.cts") = require("./process.cts");

function normalizeParts(path: string, absolute: boolean): string {
  const parts: string[] = [];
  for (const part of path.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") {
      if (parts.length > 0 && parts[parts.length - 1] !== "..") parts.pop();
      else if (!absolute) parts.push("..");
    } else {
      parts.push(part);
    }
  }
  return parts.join("/");
}

function normalize(path: string): string {
  if (path === "") return ".";
  const absolute = path.startsWith("/");
  const trailing = path.endsWith("/");
  let normal = normalizeParts(path, absolute);
  if (normal === "" && !absolute) normal = ".";
  if (normal !== "" && trailing) normal += "/";
  return absolute ? `/${normal}` : normal;
}

function resolve(...paths: string[]): string {
  let resolved = "";
  let absolute = false;
  for (let at = paths.length - 1; at >= -1 && !absolute; at--) {
    const path = at >= 0 ? String(paths[at]) : process.cwd();
    if (path === "") continue;
    resolved = `${path}/${resolved}`;
    absolute = path.startsWith("/");
  }
  const normal = normalizeParts(resolved, absolute);
  return absolute ? `/${normal}` : normal || ".";
}

function join(...paths: string[]): string {
  const joined = paths.filter((path) => path !== "").join("/");
  return joined === "" ? "." : normalize(joined);
}

function relative(from: string, to: string): string {
  const fromParts = resolve(from).split("/").filter(Boolean);
  const toParts = resolve(to).split("/").filter(Boolean);
  let common = 0;
  while (
    common < fromParts.length &&
    common < toParts.length &&
    fromParts[common] === toParts[common]
  )
    common++;
  return [...fromParts.slice(common).map(() => ".."), ...toParts.slice(common)].join("/");
}

function trimEnd(path: string): string {
  let end = path.length;
  while (end > 1 && path[end - 1] === "/") end--;
  return path.slice(0, end);
}

function dirname(path: string): string {
  if (path === "") return ".";
  const trimmed = trimEnd(path);
  const at = trimmed.lastIndexOf("/");
  if (at < 0) return ".";
  if (at === 0) return "/";
  return trimEnd(trimmed.slice(0, at));
}

function basename(path: string, suffix?: string): string {
  const trimmed = trimEnd(path);
  const base = trimmed === "/" ? "" : trimmed.slice(trimmed.lastIndexOf("/") + 1);
  return suffix && base !== suffix && base.endsWith(suffix) ? base.slice(0, -suffix.length) : base;
}

function extname(path: string): string {
  const base = basename(path);
  const at = base.lastIndexOf(".");
  return at <= 0 ? "" : base.slice(at);
}

function parse(path: string) {
  const root = path.startsWith("/") ? "/" : "";
  const base = basename(path);
  const ext = extname(path);
  const dir = dirname(path);
  return {
    root,
    dir: dir === "." && !path.includes("/") ? "" : dir,
    base,
    ext,
    name: ext ? base.slice(0, -ext.length) : base,
  };
}

function format(parts: {
  root?: string;
  dir?: string;
  base?: string;
  name?: string;
  ext?: string;
}): string {
  const base = parts.base ?? `${parts.name ?? ""}${parts.ext ?? ""}`;
  const dir = parts.dir ?? parts.root ?? "";
  if (!dir) return base;
  return dir === parts.root ? `${dir}${base}` : `${dir}/${base}`;
}

const posix = {
  sep: "/",
  delimiter: ":",
  normalize,
  resolve,
  join,
  relative,
  dirname,
  basename,
  extname,
  parse,
  format,
  isAbsolute: (path: string) => path.startsWith("/"),
  toNamespacedPath: (path: string) => path,
};

const exported = withAbsent("path", { ...posix, posix });
export = exported;
