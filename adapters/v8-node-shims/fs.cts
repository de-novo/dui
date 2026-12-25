// Leaving with step C: the synchronous file functions of Node that the worker and jsdom use, over
// the host's reads and writes, which only reach the folders of the worker's own arguments.
import { type FileStat, host, withAbsent } from "./host.cts";
const buffer: typeof import("./buffer.cts") = require("./buffer.cts");

const { Buffer } = buffer;
type Buffer = InstanceType<typeof Buffer>;

type PathLike = string | URL | Uint8Array;

function pathOf(path: PathLike): string {
  if (typeof path === "string") return path;
  if (path instanceof Uint8Array) return Buffer.from(path).toString();
  if (path.protocol !== "file:") throw new TypeError("The URL must be of scheme file");
  return decodeURIComponent(path.pathname);
}

function encodingOf(options: unknown): string | undefined {
  if (typeof options === "string") return options;
  return (options as { encoding?: string } | undefined)?.encoding ?? undefined;
}

class Stats {
  readonly size: number;
  readonly mtimeMs: number;
  readonly mtime: Date;
  readonly #kind: FileStat["kind"];
  constructor(stat: FileStat) {
    this.size = stat.size;
    this.mtimeMs = stat.mtimeMs;
    this.mtime = new Date(stat.mtimeMs);
    this.#kind = stat.kind;
  }
  isFile(): boolean {
    return this.#kind === "file";
  }
  isDirectory(): boolean {
    return this.#kind === "directory";
  }
  isSymbolicLink(): boolean {
    return this.#kind === "symlink";
  }
}

class Dirent {
  readonly name: string;
  readonly parentPath: string;
  readonly #kind: FileStat["kind"];
  constructor(name: string, parentPath: string, kind: FileStat["kind"]) {
    this.name = name;
    this.parentPath = parentPath;
    this.#kind = kind;
  }
  isFile(): boolean {
    return this.#kind === "file";
  }
  isDirectory(): boolean {
    return this.#kind === "directory";
  }
  isSymbolicLink(): boolean {
    return this.#kind === "symlink";
  }
}

function noEntry(path: string): Error {
  return Object.assign(new Error(`ENOENT: no such file or directory, stat '${path}'`), {
    code: "ENOENT",
    errno: -2,
    syscall: "stat",
    path,
  });
}

function statWith(follow: boolean) {
  return (path: PathLike, options?: { throwIfNoEntry?: boolean }): Stats | undefined => {
    const text = pathOf(path);
    const stat = host.stat(text, follow);
    if (stat) return new Stats(stat);
    if (options?.throwIfNoEntry === false) return undefined;
    throw noEntry(text);
  };
}

const statSync = statWith(true);
const lstatSync = statWith(false);

function existsSync(path: PathLike): boolean {
  try {
    return host.stat(pathOf(path), true) !== undefined;
  } catch {
    return false;
  }
}

function readFileSync(path: PathLike | number, options?: unknown): string | Buffer {
  if (typeof path === "number")
    throw new Error("dui's V8 host reads files by path, not by descriptor");
  // The host's bytes are new and ours: a view over them, not a copy.
  const read = host.readFile(pathOf(path));
  const bytes = Buffer.from(read.buffer, read.byteOffset, read.byteLength);
  const encoding = encodingOf(options);
  return encoding ? bytes.toString(encoding) : bytes;
}

function readdirSync(
  path: PathLike,
  options?: { withFileTypes?: boolean } | string,
): (string | Dirent)[] {
  const text = pathOf(path);
  const entries = host.readDir(text);
  if (typeof options === "object" && options?.withFileTypes) {
    return entries.map(([name, kind]) => new Dirent(name, text, kind));
  }
  return entries.map(([name]) => name);
}

function realpathSync(path: PathLike): string {
  return host.realPath(pathOf(path));
}
realpathSync.native = realpathSync;

function mkdirSync(path: PathLike, options?: { recursive?: boolean } | number): void {
  host.makeDir(pathOf(path), typeof options === "object" && Boolean(options?.recursive));
}

function writeFileSync(path: PathLike | number, data: string | Uint8Array): void {
  if (typeof path === "number") {
    host.write(path, data);
    return;
  }
  host.writeFile(pathOf(path), data);
}

function renameSync(from: PathLike, to: PathLike): void {
  host.rename(pathOf(from), pathOf(to));
}

/** Reads standard input only (descriptor 0), as the worker's resize exchange does. */
function readSync(
  fd: number,
  buffer: Uint8Array,
  offset = 0,
  length = buffer.length - offset,
): number {
  if (fd !== 0) throw new Error("dui's V8 host reads only standard input by descriptor");
  const bytes = host.readInput(length);
  buffer.set(bytes, offset);
  return bytes.length;
}

function writeSync(
  fd: number,
  data: string | Uint8Array,
  offset?: number,
  length?: number,
): number {
  const bytes =
    typeof data === "string"
      ? data
      : data.subarray(offset ?? 0, (offset ?? 0) + (length ?? data.length - (offset ?? 0)));
  host.write(fd, bytes);
  return typeof bytes === "string" ? Buffer.byteLength(bytes) : bytes.length;
}

const promises = withAbsent("fs/promises", {
  readFile: async (path: PathLike, options?: unknown) => readFileSync(path, options),
  writeFile: async (path: PathLike, data: string | Uint8Array) => writeFileSync(path, data),
  mkdir: async (path: PathLike, options?: { recursive?: boolean }) => mkdirSync(path, options),
  stat: async (path: PathLike) => statSync(path),
  lstat: async (path: PathLike) => lstatSync(path),
  readdir: async (path: PathLike, options?: { withFileTypes?: boolean }) =>
    readdirSync(path, options),
  realpath: async (path: PathLike) => realpathSync(path),
  rename: async (from: PathLike, to: PathLike) => renameSync(from, to),
});

const exported = withAbsent("fs", {
  existsSync,
  statSync,
  lstatSync,
  readFileSync,
  readdirSync,
  realpathSync,
  mkdirSync,
  writeFileSync,
  renameSync,
  readSync,
  writeSync,
  promises,
  Stats,
  Dirent,
  constants: { F_OK: 0, R_OK: 4, W_OK: 2, X_OK: 1 },
});
export = exported;
