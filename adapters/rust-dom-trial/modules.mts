// The built modules of a page, for the two documents that issue 2713 compares.
import { readFileSync } from "node:fs";
import path from "node:path";
import vm from "node:vm";

/** Loads modules below `root` into a context, with static and dynamic imports. */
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
      module = new vm.SourceTextModule(readFileSync(path.join(root, at), "utf8"), {
        context,
        identifier: path.join(root, at),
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
  return { evaluate, settle, names: () => [...modules.keys()] };
}
