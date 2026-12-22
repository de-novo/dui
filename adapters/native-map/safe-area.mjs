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
