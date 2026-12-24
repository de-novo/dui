import { decodeOverview } from "./overview.ts";

export function normalizeRoutePath(route?: string): string | null {
  if (!route) return null;
  const trimmed = route.trim();
  if (!trimmed) return null;
  if (trimmed === "/") return "/";
  return trimmed.replace(/\/+$/, "") || "/";
}

export function pruneGraphToScreens(
  graph: Record<string, unknown>,
  screens: { id: string; route?: string }[],
): Record<string, unknown> {
  // Reject pre-existing bad captures and links before pruning can conceal them.
  decodeOverview(graph);
  const ids = new Set(screens.map((screen) => screen.id));
  const routes = new Set(screens.map((screen) => normalizeRoutePath(screen.route)));
  const paths = new Set<string>();
  const removed = new Set<string>();
  const nodes = graph.nodes as {
    id: string;
    kind: string;
    label: string;
    screenId?: string;
    path?: string;
  }[];
  for (const node of nodes) {
    if (node.kind !== "screen") continue;
    const route = normalizeRoutePath(node.path ?? node.label);
    if (
      ids.has(node.id) ||
      ids.has(node.id.replace(/^screen:/, "")) ||
      (node.screenId && ids.has(node.screenId)) ||
      (route && routes.has(route))
    ) {
      // Only model matching normalizes aliases. Captures use exact graph labels.
      paths.add(node.label);
      continue;
    }
    removed.add(node.id);
  }
  const edges = graph.edges as { kind: string; source?: string; target?: string }[];
  // A screen plans states, and each state renders at one or more widths.
  // Only drop a descendant when all of its owners were removed.
  for (const kind of ["plans", "rendersAt"]) {
    const discarded = new Set<string>();
    const shared = new Set<string>();
    for (const { kind: relation, source, target } of edges) {
      if (relation !== kind || !source || !target) continue;
      (removed.has(source) ? discarded : shared).add(target);
    }
    for (const id of discarded) if (!shared.has(id)) removed.add(id);
  }
  const captures = (rows: unknown) =>
    (rows as { path: string }[]).filter((row) => paths.has(row.path));
  return {
    ...graph,
    nodes: nodes.filter((node) => !removed.has(node.id)),
    edges: edges.filter(
      ({ source, target }) => !(source && removed.has(source)) && !(target && removed.has(target)),
    ),
    overview: captures(graph.overview),
    ...(graph.cells !== undefined ? { cells: captures(graph.cells) } : {}),
  };
}

// Adding pages with navigation calls to discovery must not displace previously
// captured screens under a fixed cap. Hints do not prove automatic redirects.
export function selectKeepScreenIds(
  screens: { id: string; route?: string }[],
  limit: number,
  startPath?: string,
  cells: { path?: string }[] = [],
  discovery?: { navigationTargets?: Record<string, unknown> },
  modelRoutes?: string[],
): Set<string> {
  // A reviewed inventory must survive capture order changes and missing captures.
  if (modelRoutes) {
    const selected = new Set<string>();
    for (const route of modelRoutes) {
      const matches = screens.filter((screen) => screen.route === route);
      if (matches.length !== 1) throw Error("Missing or ambiguous model route " + route);
      selected.add(matches[0]!.id);
    }
    if (selected.size !== limit || modelRoutes.length !== limit)
      throw Error("Model routes do not match the archive limit");
    return selected;
  }
  const captured = new Set(cells.map((cell) => normalizeRoutePath(cell.path)));
  const hints = new Set(Object.keys(discovery?.navigationTargets ?? {}).map(normalizeRoutePath));
  const start = normalizeRoutePath(startPath);
  const chosen = new Set<string>();
  const add = (matches: (route: string) => boolean) => {
    for (const screen of screens) {
      if (chosen.size >= limit) return;
      const route = normalizeRoutePath(screen.route);
      if (route && matches(route)) chosen.add(screen.id);
    }
  };
  add((route) => route === start);
  add((route) => route === "/");
  add((route) => captured.has(route) && !hints.has(route));
  for (const screen of screens) {
    if (chosen.size >= limit) break;
    chosen.add(screen.id);
  }
  return chosen;
}
