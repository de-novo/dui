// Read syntax nodes from the project's official TypeScript for Vite 7, which has no parser API.
// `crates/dui/src/vite_routes` names the fields it needs and interprets them.
import { readFileSync } from "node:fs";
import { Buffer } from "node:buffer";
import { extname } from "node:path";
import {
  createTypeScriptCompilerRequire,
  importTypeScriptApi,
  type TypeScriptCompilerCandidate,
  typeScriptApiDisplayName,
} from "../typescript-compiler-discovery.mjs";

interface Parsed {
  invalid: boolean;
  typescript?: boolean;
  body?: unknown[];
  nodes?: Record<string, unknown>[];
}

export interface Parser {
  parse(file: string, text: string, nodes: boolean): Parsed;
  close(): void;
}

/** List nodes in visit order. A number refers to a node by its index; other numbers are dropped. */
export function flatten(
  statements: Iterable<unknown>,
  fields: (node: object) => [string, unknown][],
): Parsed {
  const nodes: Record<string, unknown>[] = [];
  const put = (value: unknown): unknown => {
    // Unpaired surrogates are not valid JSON text for the reader.
    if (typeof value === "string") return value.replace(/\p{Surrogate}/gu, "\ufffd");
    if (typeof value === "boolean" || value === null) return value;
    if (typeof value !== "object") return undefined;
    if (Symbol.iterator in value) return Array.from(value as Iterable<unknown>, put);
    const node: Record<string, unknown> = {};
    const index = nodes.push(node) - 1;
    for (const [name, field] of fields(value)) node[name] = put(field);
    return index;
  };
  return { invalid: false, body: Array.from(statements, put), nodes };
}

interface TsNode {
  kind: number;
  flags: number;
  forEachChild(visit: (child: TsNode) => void): void;
}
interface TsSourceFile extends TsNode {
  fileName: string;
  statements: Iterable<TsNode>;
  parseDiagnostics?: readonly unknown[];
}
interface TsEnums {
  SyntaxKind: Record<string, number>;
  NodeFlags: { Const: number };
}
interface Project {
  program: {
    getSourceFile(file: string): TsSourceFile | undefined;
    getSyntacticDiagnostics(file: string): readonly unknown[];
  };
}
interface Snapshot {
  getConfiguredProject?(config: string): Project | undefined;
  getProject?(config: string): Project | undefined;
  dispose(): void;
}
interface SnapshotParams {
  openProjects: string[];
  closeProjects?: string[];
}
interface Api {
  createSnapshot?(params: SnapshotParams): Snapshot;
  updateSnapshot?(params: SnapshotParams): Snapshot;
  close(): void;
}

function reader(ts: TsEnums, wanted: Record<string, string[]>) {
  // Kinds share numbers with range markers, so look the wanted names up instead of reversing.
  const names = new Map(Object.keys(wanted).map((name) => [ts.SyntaxKind[name], name]));
  return (source: TsSourceFile): Parsed => ({
    ...flatten(source.statements, (value) => {
      const node = value as TsNode;
      const kind = names.get(node.kind);
      if (kind === undefined) {
        const children: TsNode[] = [];
        node.forEachChild((child) => {
          children.push(child);
        });
        return [["children", children]];
      }
      const record = value as Record<string, unknown>;
      return [
        ["kind", kind],
        ["const", (node.flags & ts.NodeFlags.Const) !== 0],
        ...wanted[kind].map((name): [string, unknown] => [name, record[name]]),
      ];
    }),
    typescript: true,
  });
}

export async function createTypeScriptParser(fields: Record<string, string[]>): Promise<Parser> {
  const { compiler, reason }: { compiler: TypeScriptCompilerCandidate | null; reason?: string } =
    JSON.parse(readFileSync(new URL("../typescript-selection.json", import.meta.url), "utf8"));
  if (!compiler)
    throw Error(
      reason ?? "Vite 7 AST fallback requires an installed official TypeScript 6.x or 7.x compiler",
    );
  return compiler.version.startsWith("6.")
    ? typeScript6(compiler, fields)
    : typeScript7(compiler, fields);
}

function typeScript6(
  compiler: TypeScriptCompilerCandidate,
  fields: Record<string, string[]>,
): Parser {
  const ts = createTypeScriptCompilerRequire(compiler)("typescript") as TsEnums & {
    ScriptTarget: { Latest: number };
    ScriptKind: { TS: number; TSX: number };
    createSourceFile(
      file: string,
      text: string,
      target: number,
      parents: boolean,
      kind: number,
    ): TsSourceFile;
  };
  const read = reader(ts, fields);
  return {
    parse(file, text, nodes) {
      const kind = extname(file) === ".tsx" ? ts.ScriptKind.TSX : ts.ScriptKind.TS;
      const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, kind);
      const invalid = (source.parseDiagnostics ?? []).length > 0;
      return invalid || !nodes ? { invalid } : read(source);
    },
    close() {},
  };
}

async function typeScript7(
  compiler: TypeScriptCompilerCandidate,
  fields: Record<string, string[]>,
): Promise<Parser> {
  async function load(part: string): Promise<unknown> {
    const { module, specifier } = await importTypeScriptApi(compiler, part);
    if (!module)
      throw Error(
        `installed TypeScript does not expose ${typeScriptApiDisplayName(part, specifier)}`,
      );
    return module;
  }
  const { API } = (await load("sync")) as { API: new (options: object) => Api };
  const read = reader((await load("ast")) as TsEnums, fields);

  // Each source is the only file of a virtual project, so nothing else is loaded or checked.
  const directory = "/__dui_virtual__";
  const files = new Map<string, string>();
  let count = 0;
  let previous: string | undefined;
  let api: Api | undefined;
  const connect = () =>
    new API({
      cwd: directory,
      fs: {
        readFile: (path: string) => files.get(path),
        fileExists: (path: string) => files.has(path),
        directoryExists: (path: string) => path === directory,
        getAccessibleEntries: (path: string) => ({
          files:
            path === directory
              ? [...files.keys()].map((file) => file.slice(directory.length + 1))
              : [],
          directories: [],
          symlinks: undefined,
        }),
        realpath: (path: string) => path,
        stat: (path: string) => {
          const text = files.get(path);
          return text === undefined
            ? undefined
            : { mode: 0o100644, size: Buffer.byteLength(text), mtime: new Date(0) };
        },
        writeFile: (path: string, text: string) => {
          files.set(path, text);
        },
        removeFile: (path: string) => {
          files.delete(path);
        },
      },
    });

  function open(config: string): Snapshot {
    api ??= connect();
    const params = { openProjects: [config], ...(previous ? { closeProjects: [previous] } : {}) };
    const snapshot = api.createSnapshot?.(params) ?? api.updateSnapshot?.(params);
    if (!snapshot)
      throw Error("installed TypeScript does not expose API.createSnapshot or API.updateSnapshot");
    previous = config;
    return snapshot;
  }

  return {
    parse(file, text, nodes) {
      const id = ++count;
      const config = `${directory}/tsconfig.${id}.json`;
      const path = `${directory}/f${id}${extname(file)}`;
      const options = { allowJs: true, jsx: "preserve", noLib: true, types: [] };
      files.clear();
      files.set(path, text);
      files.set(config, JSON.stringify({ compilerOptions: options, files: [path] }));
      const snapshot = open(config);
      try {
        const lookup = snapshot.getConfiguredProject ?? snapshot.getProject;
        if (!lookup)
          throw Error(
            "installed TypeScript does not expose Snapshot.getConfiguredProject or Snapshot.getProject",
          );
        const program = lookup.call(snapshot, config)?.program;
        const source = program?.getSourceFile(path);
        if (!program || !source) return { invalid: true };
        const invalid = program.getSyntacticDiagnostics(source.fileName).length > 0;
        return invalid || !nodes ? { invalid } : read(source);
      } finally {
        snapshot.dispose();
      }
    },
    close() {
      api?.close();
    },
  };
}
