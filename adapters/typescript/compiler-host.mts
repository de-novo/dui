// Holds the project's own TypeScript compiler, version 6 or 7. Only Node can load it, and its
// nodes, symbols and types live only in this process. Rust reads the syntax as rows, calls the
// checker through numbered handles and takes every decision (`crates/dui/src/typescript`).
import { readFileSync, readSync, writeSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import {
  createTypeScriptCompilerRequire,
  importTypeScriptApi,
  typeScriptApiDisplayName,
  type TypeScriptCompilerCandidate,
} from "../typescript-compiler-discovery.mjs";

type Any = any;
type Project = {
  program: Any;
  checker: Any;
  files: string[];
  codes: number[];
  diagnostics: (source: Any) => { code: number }[];
};
type Compiler = {
  version: string | undefined;
  enums: Any;
  ast: Any;
  open: (config: string) => Project;
  /** Only the syntax of a file. The configuration beside it names no other file. */
  parse: (file: string) => { source: Any; invalid: boolean };
  /** The syntax of a declaration, and the file that has it. */
  declaration: (handle: Any) => Any;
  path: (handle: Any) => string | undefined;
  symbols: (checker: Any, nodes: Any[]) => Any[];
  close?: () => void;
};

const [root, planPath] = process.argv.slice(2);
const plan: { compiler: TypeScriptCompilerCandidate; fields: [string[], string[]][] } = JSON.parse(
  readFileSync(planPath, "utf8"),
);
const unopened = (config: string) => Error("compiler did not open " + config);

function version6(): Compiler {
  const ts = createTypeScriptCompilerRequire(plan.compiler)("typescript");
  return {
    version: ts.version,
    enums: ts,
    ast: ts,
    open(config) {
      const parsed = ts.getParsedCommandLineOfConfigFile(
        config,
        {},
        {
          ...ts.sys,
          onUnRecoverableConfigFileDiagnostic(diagnostic: { messageText: unknown }) {
            throw Error(ts.flattenDiagnosticMessageText(diagnostic.messageText, "\n"));
          },
        },
      );
      if (!parsed) throw unopened(config);
      const { fileNames: files, options, projectReferences, errors } = parsed;
      const program = ts.createProgram({ rootNames: files, options, projectReferences });
      return {
        program,
        checker: program.getTypeChecker(),
        files,
        codes: errors.map((error: { code: number }) => error.code),
        diagnostics: (source) => [
          ...program.getSyntacticDiagnostics(source),
          ...program.getSemanticDiagnostics(source),
        ],
      };
    },
    parse(file) {
      const source = ts.createSourceFile(file, readFileSync(file, "utf8"), ts.ScriptTarget.Latest);
      return { source, invalid: source.parseDiagnostics.length > 0 };
    },
    declaration: (node) => node,
    path: (node) => node.getSourceFile?.()?.fileName,
    symbols: (checker, nodes) => nodes.map((node) => checker.getSymbolAtLocation(node)),
  };
}

async function version7(): Promise<Compiler> {
  const load = async (part: string): Promise<Any> => {
    const { module, specifier } = await importTypeScriptApi(plan.compiler, part);
    if (module) return module;
    throw Error(
      `installed TypeScript does not expose ${typeScriptApiDisplayName(part, specifier)}`,
    );
  };
  // An installed compiler has one name or the other for these calls.
  const either = (target: Any, names: [string, string], owner: string, argument: unknown) => {
    const name = names.find((name) => typeof target?.[name] === "function");
    if (name) return target[name](argument);
    const text = names.map((name) => `${owner}.${name}`).join(" or ");
    throw Error("installed TypeScript does not expose " + text);
  };
  const enums = await load("sync");
  const ast = await load("ast");
  const api = new enums.API({ cwd: root });
  const openProject = (config: string, more: object = {}) => {
    const options = { openProjects: [config], ...more };
    const snapshot = either(api, ["createSnapshot", "updateSnapshot"], "API", options);
    const names: [string, string] = ["getConfiguredProject", "getProject"];
    const project = either(snapshot, names, "Snapshot", config);
    if (!project) throw unopened(config);
    return project;
  };
  let parsed: string | undefined;
  return {
    version: plan.compiler.version,
    enums,
    ast,
    open(config) {
      const project = openProject(config);
      const { program, checker } = project;
      return {
        program,
        checker,
        // 7.0 has a list and 7.1 a method.
        files: project.rootFiles ?? program.getRootFileNames(),
        codes: [],
        diagnostics: ({ fileName }) => [
          ...program.getSyntacticDiagnostics(fileName),
          ...program.getSemanticDiagnostics(fileName),
        ],
      };
    },
    parse(file) {
      const config = join(dirname(file), "tsconfig.json");
      const { program } = openProject(config, parsed ? { closeProjects: [parsed] } : {});
      parsed = config;
      const source = program.getSourceFile(file);
      if (!source) throw Error("compiler did not read " + file);
      return { source, invalid: program.getSyntacticDiagnostics(file).length > 0 };
    },
    declaration: (handle) => handle.resolve(),
    path: (handle) => (typeof handle.path === "string" ? handle.path : undefined),
    // One question to the compiler process for all of them.
    symbols: (checker, nodes) => (nodes.length ? checker.getSymbolAtLocation(nodes) : []),
    close: () => api.close(),
  };
}

const compiler = plan.compiler.version?.startsWith("6.") ? version6() : await version7();
/** The fields that Rust reads from each kind of node. */
const wanted = new Map<number, string[]>(
  plan.fields.flatMap(([kinds, fields]) =>
    kinds.map((kind): [number, string[]] => [compiler.ast.SyntaxKind[kind], fields]),
  ),
);
let project: Project;
// A handle is valid until the next file.
let objects: Any[] = [];
let ids = new WeakMap<object, number>();

function id(object: Any): number {
  let id = ids.get(object);
  if (id === undefined) {
    id = objects.push(object) - 1;
    ids.set(object, id);
  }
  return id;
}

/** A value as data. An object is a handle with the facts that name it. */
function encode(value: Any): unknown {
  if (typeof value === "bigint" || typeof value === "function") return undefined;
  if (value === null || typeof value !== "object") return value;
  if (Array.isArray(value)) return value.map(encode);
  return {
    ref: id(value),
    flags: value.flags,
    name: typeof value.name === "string" ? value.name : undefined,
    value: typeof value.value === "object" ? undefined : encode(value.value),
    path: compiler.path(value),
    valueDeclaration: value.valueDeclaration && encode(value.valueDeclaration),
    declarations: value.declarations?.map(encode),
  };
}

/**
 * The syntax below a node. The handles of its nodes follow each other, a parent before its children.
 * Each has four numbers in `nodes`: its kind, its start, its end and the position of its parent.
 */
function tree(top: Any) {
  const source = top.getSourceFile();
  const first = objects.length;
  const nodes: number[] = [];
  const visit = (node: Any, parent: number) => {
    const at = objects.push(node) - 1;
    ids.set(node, at);
    nodes.push(node.kind, node.getStart(source), node.end, parent);
    node.forEachChild((child: Any) => visit(child, at - first));
  };
  visit(top, -1);
  const fields = objects.slice(first).flatMap((node, at) =>
    (wanted.get(node.kind) ?? []).flatMap((name) => {
      const value = node[name];
      if (value === undefined) return [];
      if (typeof value !== "object") return [[at, name, value]];
      return [[at, name, typeof value.map === "function" ? value.map(id) : id(value)]];
    }),
  );
  return { file: source.fileName, text: source.text, first, nodes, fields };
}

function answer(request: Any): unknown {
  const target = request.on === "checker" ? project.checker : objects[request.on];
  switch (request.op) {
    case "open":
      project = compiler.open(resolve(root, request.file));
      return { files: project.files, codes: project.codes };
    case "file": {
      objects = [];
      ids = new WeakMap();
      const source = project.program.getSourceFile(resolve(root, request.file));
      if (!source) return undefined;
      const codes = project.diagnostics(source).map(({ code }) => code);
      return { codes, ...tree(source) };
    }
    case "parse": {
      objects = [];
      ids = new WeakMap();
      const { source, invalid } = compiler.parse(request.file);
      return { invalid, ...tree(source) };
    }
    case "tree":
      return tree(target);
    case "declaration": {
      const node = compiler.declaration(target);
      if (!node) return undefined;
      const source = node.getSourceFile();
      return {
        ref: id(node),
        kind: node.kind,
        start: node.getStart(source),
        file: source.fileName,
        listFlags: node.parent?.flags,
      };
    }
    case "symbols": {
      // Of the names that these nodes are. An import leads to what it imports.
      const { checker } = project;
      const nodes = request.nodes.map((ref: number) => objects[ref]);
      return compiler.symbols(checker, nodes).map((symbol) => {
        const alias = symbol && symbol.flags & compiler.enums.SymbolFlags.Alias;
        return encode(alias ? checker.getAliasedSymbol(symbol) : symbol) ?? null;
      });
    }
    case "members":
      return encode(typeof target.getTypes === "function" ? target.getTypes() : target.types);
    case "call": {
      const method = target[request.method];
      if (typeof method !== "function") {
        if (request.optional) return undefined;
        throw Error("installed TypeScript does not expose " + request.method);
      }
      const values = request.args.map((value: Any) =>
        value !== null && typeof value === "object" ? objects[value.ref] : value,
      );
      return encode(method.apply(target, values));
    }
    default:
      throw Error("unknown request " + request.op);
  }
}

function send(value: unknown) {
  // Half of a surrogate pair is no text for the reader. The first group is an escaped backslash.
  const half = /(\\\\)|\\ud[89a-f][\da-f]{2}/g;
  const text = JSON.stringify(value).replace(half, (_, kept?: string) => kept ?? "\\ufffd");
  const bytes = Buffer.from(text + "\n");
  for (let sent = 0; sent < bytes.length;) sent += writeSync(1, bytes, sent);
}

/** The lines of standard input. Reading them one by one keeps an answer short. */
function* lines() {
  const chunk = Buffer.alloc(65536);
  let rest = Buffer.alloc(0);
  for (;;) {
    const size = readSync(0, chunk);
    if (!size) return;
    rest = Buffer.concat([rest, chunk.subarray(0, size)]);
    for (let end; (end = rest.indexOf(10)) >= 0; rest = rest.subarray(end + 1))
      yield rest.toString("utf8", 0, end);
  }
}

try {
  const { TypeFlags, SymbolFlags, SignatureKind } = compiler.enums;
  const { SyntaxKind, NodeFlags } = compiler.ast;
  send({
    compiler: compiler.version,
    enums: { TypeFlags, SymbolFlags, SignatureKind, SyntaxKind, NodeFlags },
  });
  for (const line of lines()) {
    try {
      send({ value: answer(JSON.parse(line)) });
    } catch (error) {
      send({ error: String(error) });
    }
  }
} finally {
  compiler.close?.();
}
