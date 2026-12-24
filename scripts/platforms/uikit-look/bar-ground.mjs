// What an application puts behind a navigation bar and under it: a color or a picture, the bar's own
// ground with a line, a line in a color, or a picture. The pictures of an iPhone show it, and the bar
// itself is the one of the UIKit host.

const PIXEL = 0.33;
const COVER = { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 };
const UNDER = { position: "absolute", left: 0, right: 0, top: "100%" };
const GROUNDS = ["slot:background|line|shadow or has:opaque"];

const LAYERS = (facts) => [
  { name: "ground", only: ["has:opaque"], style: { ...COVER, background: "$systemBackground" } },
  { name: "background", style: COVER, slot: "background" },
  { name: "own-line", only: ["has:line"], style: { ...UNDER, height: PIXEL, background: facts.color("barLine", "navigation-bar-opaque", "line") } },
  { name: "line", style: { ...UNDER, height: PIXEL }, slot: "line" },
  { name: "shadow", style: UNDER, slot: "shadow" },
];

/// The bar with its ground. The page under it is not part of the ground.
export function onGround(facts, bar) {
  const { root } = bar;
  const page = root.parts.find(({ slot }) => slot === "content");
  const rows = root.parts.filter((part) => part !== page);
  const head = { name: "head", style: { position: "relative", direction: "column", width: "fill" }, parts: [...LAYERS(facts), ...rows.map(above)] };
  return {
    ...bar,
    open: [...bar.open, { if: GROUNDS, what: "The place of the ground behind the status bar, which belongs to the screen and not to the bar" }],
    root: { ...root, parts: [head, page] },
  };
}

/// A row that is drawn over the layers behind it.
const above = (row) => ({ ...row, style: { ...row.style, position: "relative" } });
