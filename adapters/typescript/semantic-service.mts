// Private JSON-lines binding. Only Node can load the project's sync API and
// retain live compiler handles. The Rust oracle drives the session protocol
// and names the calls that the installed generation of the API has.
import { readFileSync, writeSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import readline from "node:readline";
import { pathToFileURL } from "node:url";
import { Handles, type Project } from "./semantic/inspect.mts";

type Setup = {
  root: string;
  tsconfig: string;
  /** The compiler package and the two parts of its API, if the project has one. */
  compiler: { directory: string; api: { sync: string | null; ast: string | null } } | null;
  methods: [string, string][];
};
const setup: Setup = JSON.parse(readFileSync(process.argv[2], "utf8"));
const root = resolve(setup.root);
const tsconfig = resolve(root, setup.tsconfig);

/** Only Node resolves conditional exports. A part that does not load is absent. */
async function load(specifier: string | null | undefined): Promise<any> {
  if (!setup.compiler || !specifier) return undefined;
  try {
    const require = createRequire(join(setup.compiler.directory, "package.json"));
    return await import(pathToFileURL(require.resolve(specifier)).href);
  } catch {
    return undefined;
  }
}
const sync = await load(setup.compiler?.api.sync);
const ast = await load(setup.compiler?.api.ast);

// Inspect descriptors without invoking lazy getters on the prototype.
function present([owner, name]: [string, string]) {
  for (let at = sync?.[owner]?.prototype; at; at = Object.getPrototypeOf(at)) {
    const descriptor = Object.getOwnPropertyDescriptor(at, name);
    if (descriptor) return [descriptor.value, descriptor.get].some((f) => typeof f === "function");
  }
  return false;
}

let api: any;
let snapshot: any;
let project: Project | undefined;
let handles: Handles | undefined;
let calls: { create: string; configured: string; updates: "snapshot" | "api" };

function send(value: unknown) {
  writeSync(1, JSON.stringify(value) + "\n");
}

function closeSession() {
  try {
    api?.close?.();
  } catch {}
}

const change = (params: unknown) =>
  calls.updates === "snapshot" ? snapshot.update(params) : api.updateSnapshot(params);

const configured = (next: any): Project | undefined => next[calls.configured](tsconfig);

function replace(next: any) {
  if (snapshot && snapshot !== next) snapshot.dispose?.();
  snapshot = next;
}

/** The project stays open. A request may tell which files changed. */
function open(update: unknown): Project {
  if (project && !update) return project;
  const next = project ? change(update) : api[calls.create]({ openProjects: [tsconfig] });
  const found = configured(next);
  if (!found) throw Error("compiler did not open " + tsconfig);
  replace(next);
  return (project = found);
}

/** Opens files that no configuration names. */
function openExtra(params: unknown) {
  const next = change(params);
  const found = configured(next);
  replace(next);
  project = found ?? project;
}

send({
  probe: {
    api: Boolean(sync?.API),
    syntax: Boolean(ast?.SyntaxKind),
    methods: setup.methods.map(present),
  },
  enums: {
    NodeFlags: ast?.NodeFlags,
    SymbolFlags: sync?.SymbolFlags,
    TypeFlags: sync?.TypeFlags,
    SignatureKind: sync?.SignatureKind,
  },
});

function invoke(request: any) {
  switch (request.op) {
    case "start":
      calls = request.calls;
      api = new sync.API({ cwd: root });
      break;
    case "open": {
      const { program } = open(request.update);
      handles = new Handles(ast, project);
      return request.openFiles?.map((path: string) => Boolean(program.getSourceFile(path)));
    }
    case "extra":
      openExtra(request.params);
      break;
    case "call":
      return handles?.invoke({ snapshot, project }, request);
    case "finish":
      handles = undefined;
      break;
    case "close":
      closeSession();
      process.exit(0);
  }
}

const lines = readline.createInterface({ input: process.stdin, terminal: false });
lines.on("line", (line) => {
  const request = JSON.parse(line);
  try {
    const value = invoke(request);
    send({ id: request.id, value, rss: request.sample ? process.memoryUsage().rss : undefined });
  } catch (error) {
    send({ id: request.id, error: String(error) });
  }
});
lines.on("close", closeSession);
