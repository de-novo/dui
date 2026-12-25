// Leaving with step C of the V8 plan: Node's names over the Rust host of dui's V8 engine.
// The host functions are those of crates/dui-render-browserless/src/v8_engine.

type Bytes = Uint8Array;

export interface FileStat {
  kind: "file" | "directory" | "symlink" | "other";
  size: number;
  mtimeMs: number;
}

export interface DuiHost {
  argv: string[];
  env: Record<string, string>;
  cwd: string;
  platform: string;
  arch: string;
  createContext(key?: object): object;
  isContext(key: unknown): boolean;
  runInContext(
    code: string,
    key: object,
    filename?: string,
    line?: number,
    column?: number,
    dynamic?: number,
  ): unknown;
  setPromiseHooks(init?: Function, before?: Function, after?: Function, resolve?: Function): void;
  registerDynamic(handler: (specifier: string) => Promise<unknown>): number;
  compileModule(
    source: string,
    key: object,
    identifier: string,
    line: number,
    column: number,
    importMeta?: (meta: object) => void,
    dynamic?: number,
  ): [number, string[]];
  setLink(id: number, specifier: string, target: number): void;
  instantiate(id: number): void;
  evaluate(id: number): Promise<unknown>;
  moduleStatus(
    id: number,
  ): "unlinked" | "linking" | "linked" | "evaluating" | "evaluated" | "errored";
  moduleException(id: number): unknown;
  moduleNamespace(id: number): object;
  setTaskRunner(run: (kind: "timer" | "immediate", id: number) => void): void;
  setErrorHandlers(
    uncaught: (error: unknown) => void,
    unhandled: (reason: unknown, promise: Promise<unknown>) => void,
  ): void;
  schedule(delay: number): number;
  cancel(id: number): void;
  keepAlive(id: number, keeps: boolean): void;
  immediate(): number;
  monotonicNow(): number;
  exit(code: number): never;
  readFile(path: string): Bytes;
  stat(path: string, follow: boolean): FileStat | undefined;
  readDir(path: string): [string, FileStat["kind"]][];
  realPath(path: string): string;
  writeFile(path: string, data: Bytes | string): void;
  makeDir(path: string, recursive: boolean): void;
  rename(from: string, to: string): void;
  write(fd: number, data: Bytes | string): void;
  readInput(size: number): Bytes;
  digest(algorithm: "SHA-256" | "SHA-384" | "SHA-512", data: Bytes | string): Bytes;
  inflate(data: Bytes, raw: boolean): Bytes;
  deflate(data: Bytes, level: number): Bytes;
  brotliDecompress(data: Bytes): Bytes;
  encodeText(text: string): Bytes;
  decodeText(
    data: Bytes,
    encoding: "utf-8" | "utf-16le" | "utf-16be" | "latin1" | "windows-1252",
    fatal: boolean,
  ): string;
  structuredClone<T>(value: T): T;
  codecOpen(
    kind:
      | "deflate"
      | "deflate-raw"
      | "gzip"
      | "inflate"
      | "inflate-raw"
      | "gunzip"
      | "brotli-decompress",
  ): number;
  codecWrite(id: number, data: Bytes): Bytes;
  codecFinish(id: number): Bytes;
  codecClose(id: number): void;
  heapStatistics(): Record<string, number>;
  heapSpaceStatistics(): (Record<string, number> & { space_name: string })[];
  heapCodeStatistics(): Record<string, number>;
  resourceUsage(): [number, number, number];
  /** The resident set size now, in bytes. */
  rss(): number;
  setFlags(flags: string): void;
}

export const host: DuiHost = (globalThis as unknown as { __dui: DuiHost }).__dui;

/** A Node name this host does not have: it loads, and throws with its name when it is used. */
export function absent(name: string): any {
  const fail = () => {
    throw new Error(`dui's V8 host has no Node ${name}`);
  };
  const stand = function (this: unknown) {
    fail();
  };
  Object.defineProperty(stand, "name", { value: name.split(".").pop() });
  return new Proxy(stand, { apply: fail, construct: fail });
}

/** The given members, and every other name as `absent`, for modules that jsdom or undici read
 * while they load. */
export function withAbsent<T extends object>(module: string, members: T): T {
  return new Proxy(members, {
    get(target, key, receiver) {
      if (typeof key === "symbol" || key in target) return Reflect.get(target, key, receiver);
      if (key === "__esModule" || key === "then" || key === "default") return undefined;
      return absent(`${module}.${key}`);
    },
  });
}
