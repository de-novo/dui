export type ModelScreen = { id: string; route?: string; component: string; layoutChain?: string[] };
type ModelComponent = { id: string; root?: unknown };
type ModelEdge = { id: string; from: string; to?: { kind?: string; screen?: string } };
type ModelMotion = { id: string; target: string };
type ModelStyleEvidence = { screen?: string; [key: string]: unknown };
type ModelDocumentStyle = {
  displayClasses?: Record<string, unknown[]>;
  styleEvidence?: ModelStyleEvidence[];
  [key: string]: unknown;
};
export type SourceModelDoc = {
  screens?: ModelScreen[];
  components?: ModelComponent[];
  edges?: ModelEdge[];
  motion?: ModelMotion[];
  documentStyle?: ModelDocumentStyle;
  [key: string]: unknown;
};

function collectNodeIdsAndInstances(
  value: unknown,
  nodeIds: Set<string>,
  instanceComponents: Set<string>,
) {
  if (!value || typeof value !== "object") return;
  if (Array.isArray(value)) {
    for (const item of value) collectNodeIdsAndInstances(item, nodeIds, instanceComponents);
    return;
  }
  const obj = value as Record<string, unknown>;
  if (typeof obj.kind === "string" && typeof obj.id === "string") {
    nodeIds.add(obj.id);
    if (obj.kind === "instance" && typeof obj.component === "string") {
      instanceComponents.add(obj.component);
    }
  }
  for (const child of Object.values(obj)) {
    if (child && typeof child === "object") {
      collectNodeIdsAndInstances(child, nodeIds, instanceComponents);
    }
  }
}

export function pruneSourceModelDoc(
  doc: SourceModelDoc,
  keepScreenIds: Set<string>,
): SourceModelDoc {
  const screens = (doc.screens ?? []).filter((s) => keepScreenIds.has(s.id));
  const componentsById = new Map((doc.components ?? []).map((c) => [c.id, c]));
  const keepComponentIds = new Set<string>();
  const queue: string[] = [];
  const enqueue = (id: string) => {
    if (keepComponentIds.has(id) || !componentsById.has(id)) return;
    keepComponentIds.add(id);
    queue.push(id);
  };
  for (const screen of screens) {
    enqueue(screen.component);
    for (const layoutId of screen.layoutChain ?? []) enqueue(layoutId);
  }
  const keepNodeIds = new Set<string>();
  while (queue.length > 0) {
    const id = queue.shift()!;
    const component = componentsById.get(id);
    if (!component) continue;
    const refs = new Set<string>();
    collectNodeIdsAndInstances(component.root, keepNodeIds, refs);
    for (const ref of refs) enqueue(ref);
  }
  const components = (doc.components ?? []).filter((c) => keepComponentIds.has(c.id));
  const edges = (doc.edges ?? []).filter(
    (edge) =>
      keepNodeIds.has(edge.from) &&
      (edge.to?.kind !== "screen" || (edge.to.screen ? keepScreenIds.has(edge.to.screen) : false)),
  );
  const motion = (doc.motion ?? []).filter((m) => keepNodeIds.has(m.target));
  const documentStyle = doc.documentStyle && { ...doc.documentStyle };
  if (documentStyle?.displayClasses) {
    // Only drop owners removed here. Global rules and pre-existing errors survive.
    const classes = { ...documentStyle.displayClasses };
    for (const id of componentsById.keys()) {
      if (id !== "*" && !keepComponentIds.has(id)) delete classes[id];
    }
    if (Object.keys(classes).length) documentStyle.displayClasses = classes;
    else delete documentStyle.displayClasses;
  }
  if (documentStyle?.styleEvidence) {
    const removed = new Set(doc.screens?.filter((s) => !keepScreenIds.has(s.id)).map((s) => s.id));
    const evidence = documentStyle.styleEvidence.filter(
      (entry) => !entry.screen || !removed.has(entry.screen),
    );
    if (evidence.length) documentStyle.styleEvidence = evidence;
    else delete documentStyle.styleEvidence;
  }
  const result: SourceModelDoc = {
    ...doc,
    screens,
    components,
    ...(doc.edges ? { edges } : {}),
    ...(doc.motion ? { motion } : {}),
  };
  if (documentStyle) {
    if (Object.keys(documentStyle).length) result.documentStyle = documentStyle;
    else if (Object.keys(doc.documentStyle ?? {}).length) delete result.documentStyle;
  }
  return result;
}

/**
 * CPU time one screen may use while the demo is built. The heaviest showcase screen needs about the
 * CLI default of 10 s, so slower CI machines crossed it. The CLI default itself is unchanged.
 */
export const SCREEN_EXECUTION_MS = 20_000;

// The CLI executes retained screens sequentially within one viewport command.
// This outer deadline does not change the sandbox limits on individual runs.
export function viewportTimeoutMs(screens: number, execute: boolean): number {
  const staticBudget = 300_000;
  if (!execute) return staticBudget;
  return Math.min(900_000, Math.max(staticBudget, screens * 90_000));
}
