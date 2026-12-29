// Runs inside dui's confined worker, after its Rust code appended a call of `observe` with the
// evidence to read. Only code in the same JavaScript engine can hold the functions and lazy
// modules of a route table. It writes them down as data; every decision about them is in
// `crates/dui/src/route_inventory`.
type Any = any;
type Evidence = {
  target: string;
  full: string | null;
  setup: { specifier: string; module: string }[];
  redirectKey: string | null;
};
const MAX_DEPTH = 24;
const text = (value: unknown) => (typeof value === "string" ? value : undefined);
const message = (error: Any) => (error instanceof Error ? error.message : String(error));
const source = (value: Any) =>
  typeof value === "function" ? Function.prototype.toString.call(value) : undefined;

/** The routes of a router configuration. A lazy module runs only where a screen can follow. */
async function routes(list: Any[], redirectKey: string | null, depth: number): Promise<Any[]> {
  const rows: Any[] = [];
  for (const route of list) {
    if (depth > MAX_DEPTH || !route || typeof route !== "object") {
      rows.push(null);
      continue;
    }
    const path = text(route.path);
    const row: Any = { path, matched: typeof route.matcher === "function" };
    rows.push(row);
    const redirect = redirectKey ? route[redirectKey] : undefined;
    if (redirect !== undefined && redirect !== null)
      row.redirect = { to: text(redirect), type: typeof redirect };
    if (row.matched || path?.includes("*") || row.redirect) continue;
    row.index = route.index === true;
    row.component = source(route.loadComponent);
    row.lazy = source(route.loadChildren);
    let children = route.children;
    if (row.lazy) {
      try {
        const loaded = await route.loadChildren();
        children = Array.isArray(loaded) ? loaded : (loaded.routes ?? loaded.default);
      } catch (error) {
        children = undefined;
        row.error = String(error);
      }
    }
    if (Array.isArray(children)) row.children = await routes(children, redirectKey, depth + 1);
  }
  return rows;
}

const manifest = (value: Any) => ({
  client: { start: text(value?.client?.start), app: text(value?.client?.app) },
  routes: Array.isArray(value?.routes)
    ? value.routes
        .filter((route: Any) => route?.page)
        .map(({ id, page, pattern, params }: Any) => ({
          id: String(id),
          leaf: page.leaf,
          layouts: page.layouts,
          matcher:
            pattern instanceof RegExp
              ? { regex: pattern.source, flags: pattern.flags, params: params ?? null }
              : undefined,
        }))
    : undefined,
});

async function read(evidence: Evidence, module: Any) {
  const declared = module.routes ?? module.default;
  const published = module.manifest?.prerendered_routes;
  const pages =
    published instanceof Set ? [...published].filter((path) => typeof path === "string") : [];
  let full: Any;
  if (published instanceof Set && published.size && evidence.full)
    full = await import(evidence.full).then(
      (loaded) => manifest(loaded.manifest),
      () => undefined,
    );
  const dictionary = module.dictionary;
  return {
    routes: Array.isArray(declared) ? await routes(declared, evidence.redirectKey, 0) : undefined,
    manifest: module.manifest ? manifest(module.manifest) : undefined,
    prerendered: published instanceof Set && published.size ? pages : undefined,
    full,
    dictionary:
      dictionary && typeof dictionary === "object" ? Object.entries(dictionary) : undefined,
  };
}

export async function observe(evidence: Evidence, name: string) {
  const probe: Any = { status: "running", setupErrors: [] };
  Reflect.set(globalThis, name, probe);
  try {
    for (const { specifier, module } of evidence.setup) {
      try {
        await import(module);
      } catch (error) {
        probe.setupErrors.push({ specifier, error: message(error) });
      }
    }
    // The worker shortens long lists in a value, but not a text.
    probe.result = JSON.stringify(await read(evidence, await import(evidence.target)));
    probe.status = "ok";
  } catch (error) {
    probe.status = "error";
    probe.error = message(error);
  }
}
