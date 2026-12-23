// A page with its bars: the title above, the tabs below or, on an iPad, the sidebar over its
// start. The page reaches under the sidebar, and UIKit answers how much of it that covers.
export const page = (facts) => ({
  source: "tabs",
  open: [{ if: ["slot:sidebar"], what: "A page that tiles beside its sidebar, or draws under it on purpose; content stands beside it here" }],
  root: {
    name: "page",
    style: { position: "relative", direction: "column", width: "fill", height: "fill", background: "$systemBackground", color: "$label" },
    when: [{ if: ["slot:sidebar"], style: { paddingStart: facts.case("tab-sidebar").parts.covered } }],
    parts: [
      { name: "navigation-bar", style: { direction: "column" }, slot: "navigation-bar" },
      { name: "content", type: "body", style: { direction: "column", grow: 1 }, slot: "content" },
      { name: "tab-bar", style: { direction: "column" }, slot: "tab-bar" },
      { name: "sidebar", only: ["slot:sidebar"], style: { position: "absolute", left: 0, top: 0, bottom: 0, direction: "column" }, slot: "sidebar" },
    ],
  },
});
