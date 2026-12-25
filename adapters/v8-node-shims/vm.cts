// Leaving with step C: Node's `vm` over the host's contexts and modules. The host keeps what
// stays (contexts named by their global, module records, import() and import.meta); this file
// only gives them Node's names and Node's order of linking.
import { host, withAbsent } from "./host.cts";

const DONT_CONTEXTIFY = Symbol("vm.constants.DONT_CONTEXTIFY");

interface ScriptOptions {
  filename?: string;
  lineOffset?: number;
  columnOffset?: number;
  importModuleDynamically?: (specifier: string, referrer: unknown) => Promise<unknown>;
}

/** The number of an import() handler that loads, links and evaluates what `load` gives. */
function dynamicHandler(
  load: ScriptOptions["importModuleDynamically"],
  referrer: () => unknown,
): number | undefined {
  if (!load) return undefined;
  return host.registerDynamic(async (specifier) => {
    const module = await load(specifier, referrer());
    if (!(module instanceof SourceTextModule)) return module;
    if (module.status === "unlinked")
      await module.link(() => {
        throw new Error(`the module of import('${specifier}') was not linked`);
      });
    if (module.status === "linked") await module.evaluate();
    return module.namespace;
  });
}

function createContext(given?: object | symbol): object {
  if (given === undefined || given === DONT_CONTEXTIFY) return host.createContext();
  if (typeof given !== "object" || given === null) {
    throw new TypeError(
      'The "contextObject" argument must be an object or vm.constants.DONT_CONTEXTIFY',
    );
  }
  if (Object.keys(given).length > 0) {
    throw new Error("dui's V8 host contextifies only empty objects");
  }
  return host.createContext(given);
}

function runInContext(
  code: string,
  context: object,
  options: ScriptOptions | string = {},
): unknown {
  const {
    filename,
    lineOffset = 0,
    columnOffset = 0,
    importModuleDynamically,
  } = typeof options === "string" ? { filename: options } : options;
  const dynamic = dynamicHandler(importModuleDynamically, () => undefined);
  return host.runInContext(
    String(code),
    context,
    filename,
    lineOffset,
    columnOffset,
    dynamic ?? -1,
  );
}

type Linker = (
  specifier: string,
  referrer: SourceTextModule,
) => SourceTextModule | Promise<SourceTextModule>;

interface ModuleOptions extends ScriptOptions {
  context?: object;
  identifier?: string;
  initializeImportMeta?: (meta: object, module: SourceTextModule) => void;
}

class SourceTextModule {
  readonly identifier: string;
  readonly context: object;
  readonly #id: number;
  readonly #requests: string[];
  #filling: Promise<void> | undefined;

  constructor(source: string, options: ModuleOptions = {}) {
    this.context = options.context ?? globalThis;
    this.identifier = options.identifier ?? "vm:module";
    const meta = options.initializeImportMeta;
    const dynamic = dynamicHandler(options.importModuleDynamically, () => this);
    [this.#id, this.#requests] = host.compileModule(
      String(source),
      this.context,
      this.identifier,
      options.lineOffset ?? 0,
      options.columnOffset ?? 0,
      meta ? (object) => meta(object, this) : undefined,
      dynamic ?? -1,
    );
  }

  get status() {
    return host.moduleStatus(this.#id);
  }
  get error(): unknown {
    if (this.status !== "errored") throw new Error("Module status must be errored");
    return host.moduleException(this.#id);
  }
  get namespace(): object {
    return host.moduleNamespace(this.#id);
  }
  get dependencySpecifiers(): readonly string[] {
    return this.#requests;
  }
  get moduleRequests() {
    return this.#requests.map((specifier) => ({ specifier, attributes: {} }));
  }

  /** Asks `linker` for every import below this module, then links the whole graph. */
  #fill(linker: Linker): Promise<void> {
    this.#filling ??= (async () => {
      for (const specifier of this.#requests) {
        const target = await linker(specifier, this);
        if (!(target instanceof SourceTextModule))
          throw new TypeError(`the linker gave no module for '${specifier}'`);
        host.setLink(this.#id, specifier, target.#id);
        if (target.status === "unlinked") await target.#fill(linker);
      }
    })();
    return this.#filling;
  }

  async link(linker: Linker): Promise<void> {
    if (this.status !== "unlinked") throw new Error("Module status must be unlinked");
    await this.#fill(linker);
    if (this.status === "unlinked") host.instantiate(this.#id);
  }

  async evaluate(): Promise<void> {
    const status = this.status;
    if (status === "unlinked" || status === "linking")
      throw new Error("Module status must be one of linked, evaluated, or errored");
    if (status === "errored") throw this.error;
    await host.evaluate(this.#id);
    if (this.status === "errored") throw this.error;
  }
}

const exported = withAbsent("vm", {
  constants: {
    DONT_CONTEXTIFY,
    USE_MAIN_CONTEXT_DEFAULT_LOADER: Symbol("vm.constants.USE_MAIN_CONTEXT_DEFAULT_LOADER"),
  },
  createContext,
  isContext: (value: unknown) => host.isContext(value),
  runInContext,
  SourceTextModule,
});
export = exported;
