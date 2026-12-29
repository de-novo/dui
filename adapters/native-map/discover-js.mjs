// Syntax host of the native screen map: parse the files that dui names with the project's own
// official TypeScript compiler. It selects nothing; `crates/dui/src/native_map/javascript` reads
// the trees. One JSON request per line of stdin gets one JSON reply per line of stdout.
import { Buffer } from "node:buffer";
import { readFileSync } from "node:fs";
import { extname } from "node:path";
import { createInterface } from "node:readline";
import {
  createTypeScriptCompilerRequire,
  discoverTypeScriptCompiler,
  importTypeScriptApi,
  typeScriptApiDisplayName,
} from "../typescript-compiler-discovery.mjs";

// The TypeScript 7 API reads ASTs from a program snapshot. Give it only the
// collected sources and a private in-memory config so imports are never loaded.
async function open(root, files) {
  const discovery = discoverTypeScriptCompiler(root, { allowTypeScript6: true });
  const compiler = discovery.compiler;
  if (!compiler) {
    throw Error(discovery.reason ?? "The project's official typescript package is required");
  }
  const req = createTypeScriptCompilerRequire(compiler);
  const pkg = compiler.manifest;
  if (pkg.version.startsWith("6.")) {
    const ts = req("typescript");
    return {
      kinds: ts.SyntaxKind,
      constFlag: ts.NodeFlags.Const,
      file(path) {
        const text = readFileSync(path, "utf8");
        const sf = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true);
        return sf.parseDiagnostics.length ? undefined : sf;
      },
      close() {},
    };
  }
  if (!pkg.version.startsWith("7."))
    throw Error("Unsupported TypeScript syntax API " + pkg.version);
  const load = async (name) => {
    const loaded = await importTypeScriptApi(compiler, name);
    if (!loaded.module) {
      throw Error(
        `installed TypeScript does not expose ${typeScriptApiDisplayName(name, loaded.specifier)}`,
      );
    }
    return loaded.module;
  };
  const [{ API }, { SyntaxKind, NodeFlags }] = await Promise.all([load("sync"), load("ast")]);
  const virtual = "/__dui_native_inventory__";
  const config = virtual + "/tsconfig.json";
  const ids = new Map(files.map((file, i) => [file, virtual + "/s" + i + extname(file)]));
  const paths = new Map([...ids].map(([path, id]) => [id, path]));
  const configText = JSON.stringify({
    compilerOptions: { allowJs: true, jsx: "preserve", noLib: true, noResolve: true, types: [] },
    files: [...paths.keys()],
  });
  const read = (p) =>
    p === config ? configText : paths.has(p) ? readFileSync(paths.get(p), "utf8") : undefined;
  const none = { files: [], directories: [], symlinks: undefined };
  const names = [config, ...paths.keys()].map((file) => file.slice(virtual.length + 1));
  const api = new API({
    cwd: virtual,
    fs: {
      readFile: read,
      fileExists: (p) => p === config || paths.has(p),
      directoryExists: (p) => p === virtual,
      getAccessibleEntries: (p) => (p === virtual ? { ...none, files: names } : none),
      realpath: (p) => p,
      stat: (p) => {
        const text = read(p);
        return text === undefined
          ? undefined
          : { mode: 0o100644, size: Buffer.byteLength(text), mtime: new Date(0) };
      },
      writeFile: () => {},
      removeFile: () => {},
    },
  });
  try {
    const params = { openProjects: [config] };
    const snapshot =
      typeof api.createSnapshot === "function"
        ? api.createSnapshot(params)
        : api.updateSnapshot(params);
    const project =
      typeof snapshot.getConfiguredProject === "function"
        ? snapshot.getConfiguredProject(config)
        : snapshot.getProject(config);
    const program = project?.program;
    if (!program) throw Error("TypeScript could not open the source inventory");
    return {
      kinds: SyntaxKind,
      constFlag: NodeFlags.Const,
      file(path) {
        const id = ids.get(path);
        const sf = program.getSourceFile(id);
        return sf && !program.getSyntacticDiagnostics(id).length ? sf : undefined;
      },
      close() {
        snapshot.dispose();
        api.close();
      },
    };
  } catch (error) {
    api.close();
    throw error;
  }
}

// Every node once, in a flat list, so a deep tree needs no recursion here or in dui. A link is
// the index of a requested field followed by the indexes of the nodes that the field holds.
function flatten(sf, fields) {
  const queue = [sf];
  const indexes = new Map([[sf, 0]]);
  const index = (node) => {
    if (!indexes.has(node)) indexes.set(node, queue.push(node) - 1);
    return indexes.get(node);
  };
  const nodes = [];
  for (const node of queue) {
    const children = [];
    node.forEachChild((child) => {
      children.push(index(child));
    });
    const links = [];
    for (const [i, field] of fields.entries()) {
      const value = node[field];
      if (Array.isArray(value)) links.push([i, ...Array.from(value, index)]);
      else if (value && typeof value === "object") links.push([i, index(value)]);
    }
    nodes.push({
      kind: node.kind,
      pos: node.pos,
      start: node.getStart(sf),
      end: node.end,
      flags: node.flags,
      operator: node.operator,
      typeOnly: Boolean(node.isTypeOnly),
      exportEquals: Boolean(node.isExportEquals),
      text: typeof node.text === "string" ? node.text.toWellFormed() : undefined,
      children,
      links,
    });
  }
  return nodes;
}

let compiler;
let fields;
for await (const line of createInterface({ input: process.stdin })) {
  let reply;
  try {
    const request = JSON.parse(line);
    if (compiler) {
      const sf = compiler.file(request.file);
      reply = { nodes: sf ? flatten(sf, fields) : null };
    } else {
      fields = request.fields;
      compiler = await open(request.root, request.files);
      reply = { kinds: compiler.kinds, constFlag: compiler.constFlag };
    }
  } catch (error) {
    reply = { error: String(error.message).split("\n")[0] };
  }
  console.log(JSON.stringify(reply));
}
compiler?.close();
