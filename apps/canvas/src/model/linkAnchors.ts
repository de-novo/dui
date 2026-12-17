// Where on a capture a link edge starts (docs/en/web-viewer.md, links): the anchors in the
// capture's recorded element tree whose `href` resolves to the target screen.
import type { Cell, Screen, ScreenLink } from "../data/overview";

/** A rectangle as fractions of the capture's width and height. */
export type AnchorBox = { x: number; y: number; width: number; height: number };

const base = "http://dui.invalid";

/** The path a screen is captured at, as links compare it: no hash, `index.html` dropped. */
export function linkPath(path: string): string {
  const url = new URL(path, base);
  const pathname = url.pathname.replace(/\/index\.html$/, "/");
  return pathname + url.search;
}

export type ModelAnchorCandidate = {
  nodeId?: string;
  href?: string;
  box: AnchorBox;
};

function record(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

export function screenPairKey(source: string, target: string): string {
  return JSON.stringify([source, target]);
}

export function modelEdgeNodeIdsByPair(
  model: { edges?: unknown } | undefined,
  links: readonly ScreenLink[],
): Map<string, Set<string>> {
  const modelEdges = new Map<string, { from: string; screen: string }>();
  for (const raw of Array.isArray(model?.edges) ? model.edges : []) {
    if (!record(raw) || typeof raw.id !== "string" || typeof raw.from !== "string") continue;
    const to = raw.to;
    if (record(to) && to.kind === "screen" && typeof to.screen === "string") {
      modelEdges.set(raw.id, { from: raw.from, screen: to.screen });
    }
  }
  const byPair = new Map<string, Set<string>>();
  for (const link of links) {
    if (!link.modelEdge) continue;
    const edge = modelEdges.get(link.modelEdge);
    if (!edge || edge.screen !== link.target) continue;
    const key = screenPairKey(link.source, link.target);
    const ids = byPair.get(key) ?? new Set<string>();
    ids.add(edge.from);
    byPair.set(key, ids);
  }
  return byPair;
}

/** Retain href-only sources even when the model has no node IDs for them. */
export function navigationSources(
  links: readonly Pick<ScreenLink, "source" | "target" | "origin">[],
  byPair: ReadonlyMap<string, ReadonlySet<string>>,
) {
  const sources = new Map<string, Set<string>>();
  for (const { source, target, origin } of links) {
    if (origin === "overlay") continue;
    const ids = sources.get(source) ?? new Set<string>();
    for (const id of byPair.get(screenPairKey(source, target)) ?? []) ids.add(id);
    sources.set(source, ids);
  }
  return sources;
}

/** The first four distinct, reachable destinations in archive order per phone card. */
export function deckLinks(
  screens: readonly Screen[],
  links: readonly Pick<ScreenLink, "source" | "target">[],
) {
  const byId = new Map(screens.map((screen) => [screen.id, screen]));
  const result = new Map<string, Screen[]>();
  for (const { source, target } of links) {
    const screen = byId.get(target);
    if (!screen || source === target) continue;
    const list = result.get(source) ?? [];
    if (list.length === 4 || list.includes(screen)) continue;
    list.push(screen);
    result.set(source, list);
  }
  return result;
}

export function hrefLeadsTo(href: string, sourcePath: string, targetPath: string): boolean {
  try {
    const url = new URL(href, new URL(sourcePath, base));
    return url.origin === base && linkPath(url.pathname + url.search) === linkPath(targetPath);
  } catch {
    return false;
  }
}

export function modelAnchorsTo(
  candidates: readonly ModelAnchorCandidate[] | undefined,
  sourcePath: string,
  targetPath: string,
  nodeIds: ReadonlySet<string> | undefined,
): AnchorBox[] {
  const boxes: AnchorBox[] = [];
  for (const candidate of candidates ?? []) {
    const provenByModel = candidate.nodeId !== undefined && nodeIds?.has(candidate.nodeId) === true;
    const provenByHref =
      candidate.href !== undefined && hrefLeadsTo(candidate.href, sourcePath, targetPath);
    if (provenByModel || provenByHref) boxes.push(candidate.box);
  }
  return boxes;
}

function measuredBox(frameRect: DOMRect, rect: DOMRect): AnchorBox | undefined {
  if (frameRect.width <= 0 || frameRect.height <= 0 || rect.width <= 0 || rect.height <= 0) {
    return undefined;
  }
  const x = (rect.x - frameRect.x) / frameRect.width;
  const y = (rect.y - frameRect.y) / frameRect.height;
  const width = rect.width / frameRect.width;
  const height = rect.height / frameRect.height;
  if (x + width <= 0 || y < 0 || y >= 1) return undefined;
  const left = Math.max(0, x);
  const right = Math.min(1, x + width);
  if (right <= left) return undefined;
  return {
    x: left,
    y,
    width: right - left,
    height: Math.min(height, 1 - y),
  };
}

function visiblyRendered(element: Element): boolean {
  if (typeof element.checkVisibility !== "function") return true;
  try {
    return element.checkVisibility({ checkVisibilityCSS: true, checkOpacity: true });
  } catch {
    return true;
  }
}

function cssString(value: string): string {
  return `"${value.replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"`;
}

export function measureModelAnchorCandidates(
  root: ParentNode,
  frame: Element,
  navigationNodeIds: ReadonlySet<string>,
): ModelAnchorCandidate[] {
  let frameRect: DOMRect | undefined;
  const candidates: ModelAnchorCandidate[] = [];
  const modelNodeSelectors = [...navigationNodeIds].map(
    (id) => `[data-model-node=${cssString(id)}]`,
  );
  const selector = ["a[href]", ...modelNodeSelectors].join(",");
  for (const element of root.querySelectorAll(selector)) {
    const nodeId = element.getAttribute("data-model-node") ?? undefined;
    const href =
      element.tagName.toLowerCase() === "a"
        ? (element.getAttribute("href") ?? undefined)
        : undefined;
    if (!href && !(nodeId && navigationNodeIds.has(nodeId))) continue;
    if (!visiblyRendered(element)) continue;
    frameRect ??= frame.getBoundingClientRect();
    const box = measuredBox(frameRect, element.getBoundingClientRect());
    if (box) candidates.push({ ...(nodeId ? { nodeId } : {}), ...(href ? { href } : {}), box });
  }
  return candidates;
}

/** The capture with a render tree behind what a card shows: map cards show overview entries,
 * which carry the image but not the tree. */
export function treeCell(screen: Screen, shown: Cell | undefined): Cell | undefined {
  if (!shown) return undefined;
  if (shown.renderTree?.length) return shown;
  return (
    screen.cells.find((c) => c.image === shown.image && c.renderTree?.length) ??
    screen.cells.find((c) => c.width === shown.width && !c.state && c.renderTree?.length)
  );
}

/** Anchors on `cell` (captured at `sourcePath`) that lead to `targetPath`, in document order. */
export function anchorsTo(cell: Cell | undefined, sourcePath: string, targetPath: string) {
  const tree = cell?.renderTree;
  if (!cell || !tree?.length) return [];
  // The PNG may be taken at a device scale other than 1; rectangles are in CSS pixels.
  const cssHeight =
    cell.imageWidth && cell.imageHeight
      ? (cell.imageHeight * cell.width) / cell.imageWidth
      : undefined;
  if (!cssHeight) return [];
  const boxes: AnchorBox[] = [];
  for (const node of tree) {
    const href = node.attributes?.href;
    if (node.tag !== "a" || !href) continue;
    if (!hrefLeadsTo(href, sourcePath, targetPath)) continue;
    const { x, y, width, height } = node.rect;
    if (width <= 0 || height <= 0 || x + width <= 0 || y < 0 || y >= cssHeight) continue;
    const left = Math.max(0, x);
    boxes.push({
      x: left / cell.width,
      y: y / cssHeight,
      width: Math.min(width - (left - x), cell.width - left) / cell.width,
      height: Math.min(height, cssHeight - y) / cssHeight,
    });
  }
  return boxes;
}
