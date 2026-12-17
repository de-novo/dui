import type { Model } from "./modelDocument";

type Screens = NonNullable<Model["screens"]>;
type Routes = { byId: Map<string, string | undefined>; paths: Set<string> };
// Hot patches replace the screen array. Retire its index with the old model.
const indexes = new WeakMap<Screens, Map<string, Routes>>();

function index(screens: Screens) {
  let result = indexes.get(screens);
  if (result) return result;
  result = new Map<string, Routes>();
  for (const { component, id, route } of screens) {
    const routes = result.get(component) ?? {
      byId: new Map<string, string | undefined>(),
      paths: new Set<string>(),
    };
    const path = typeof route === "string" && route ? route : undefined;
    routes.byId.set(id, routes.byId.has(id) ? undefined : path);
    if (path) routes.paths.add(path);
    result.set(component, routes);
  }
  indexes.set(screens, result);
  return result;
}

export function executionRouteForScreen(
  sourceModel: Pick<Model, "screens"> | undefined,
  screen: { id: string; path: string; component?: string },
): string | undefined {
  if (!sourceModel?.screens || !screen.component) return undefined;
  const routes = index(sourceModel.screens).get(screen.component);
  return (
    routes?.byId.get(screen.id) ??
    (screen.path.startsWith("/") && routes?.paths.has(screen.path) ? screen.path : undefined)
  );
}
