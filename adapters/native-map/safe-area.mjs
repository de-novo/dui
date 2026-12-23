// The safe-area regions a view extends into: SwiftUI `ignoresSafeArea(_:edges:)`, whose
// regions are `.all`, `.container` or `.keyboard` and whose edges are an `Edge.Set`, both
// `.all` by default (SwiftUICore.swiftinterface). The model writes one region word, then the
// edges as `top`, `bottom`, `start` and `end`; without edge words every edge is meant.

const REGIONS = new Set(["all", "container", "keyboard"]);
const EDGES = {
  top: ["top"],
  bottom: ["bottom"],
  leading: ["start"],
  trailing: ["end"],
  horizontal: ["start", "end"],
  vertical: ["top", "bottom"],
};
const ORDER = ["top", "bottom", "start", "end"];

/** `{ regions, edges }` as the call's arguments, each `{ value }`. */
export function safeAreaIgnore(value, unit) {
  if (unit !== undefined || !value) return;
  const region = value.regions?.value;
  const edges = [value.edges?.value].flat();
  if (!REGIONS.has(region) || edges.length === 0) return;
  if (edges.includes("all")) return { kind: "keyword", value: region };
  const words = new Set();
  for (const edge of edges) {
    if (!Object.hasOwn(EDGES, edge)) return;
    for (const word of EDGES[edge]) words.add(word);
  }
  return { kind: "keyword", value: [region, ...ORDER.filter((word) => words.has(word))].join(" ") };
}

const list = (value) => (value === undefined || value === null ? undefined : [value].flat());

/** `safeAreaRegions` of a hosting controller: "the safe area regions that this view controller
 * adds to its view". A region left out is one the content extends into. */
export function safeAreaRegions(value, unit) {
  const kept = list(value);
  if (unit !== undefined || !kept || !kept.every((region) => REGIONS.has(region))) return;
  const keeps = (region) => kept.includes("all") || kept.includes(region);
  const lost = ["container", "keyboard"].filter((region) => !keeps(region));
  return { kind: "keyword", value: ["auto", lost[0], "all"][lost.length] };
}

const RECT_EDGES = { ...EDGES, all: ORDER };

/** `edgesForExtendedLayout`: the edges at which the view runs under the bars. */
export function extendedEdges(value, unit, { direction }) {
  const edges = list(value);
  if (unit !== undefined || !edges) return;
  const words = new Set();
  for (const edge of edges) {
    if (edge === "none") continue;
    const side = { ltr: { left: "start", right: "end" }, rtl: { left: "end", right: "start" } }[direction]?.[edge];
    const named = side ? [side] : RECT_EDGES[edge];
    if (!named) return;
    named.forEach((word) => words.add(word));
  }
  if (!words.size) return { kind: "keyword", value: "auto" };
  const named = words.size === ORDER.length ? [] : ORDER.filter((word) => words.has(word));
  return { kind: "keyword", value: ["container", ...named].join(" ") };
}
