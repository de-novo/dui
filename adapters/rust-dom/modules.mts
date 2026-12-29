// The built modules of a page, with static and dynamic imports.
import path from "node:path";
import vm from "node:vm";
import { insideRoot, readArtifact } from "../browserless-execute/host/artifacts.mjs";

/** Loads modules below `root` into a context. */
export function pageModules(context: vm.Context, root: string, address: string) {
  const modules = new Map<string, vm.SourceTextModule>();
  let waiting = 0;
  function load(specifier: string, from: string) {
    if (!/^(\.?\.)?\//.test(specifier)) throw new TypeError(`no module ${specifier}`);
    const at = specifier.startsWith("/")
      ? specifier
      : path.posix.join(path.dirname(from), specifier);
    let module = modules.get(at);
    if (!module) {
      const file = path.join(root, at);
      if (!insideRoot(file)) throw new TypeError(`no module ${specifier}`);
      module = new vm.SourceTextModule(readArtifact(file, "utf8", "asset"), {
        context,
        identifier: file,
        initializeImportMeta: (meta) => (meta.url = new URL(at, address).href),
        importModuleDynamically: (other) => evaluate(other, at) as any,
      });
      modules.set(at, module);
    }
    return module;
  }
  async function evaluate(specifier: string, from = "/") {
    waiting++;
    try {
      const module = load(specifier, from);
      const name = (other: vm.Module) => `/${path.relative(root, other.identifier)}`;
      if (module.status === "unlinked") await module.link((next, by) => load(next, name(by)));
      await module.evaluate();
      return module;
    } finally {
      waiting--;
    }
  }
  /** Runs the microtasks and the imports that are not finished. */
  async function settle() {
    do await new Promise((resolve) => setImmediate(resolve));
    while (waiting);
  }
  return { evaluate, settle, files: () => [...modules.keys()].map((at) => path.join(root, at)) };
}
