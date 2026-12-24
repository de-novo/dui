// A split view: the column of the sidebar, the page and the inspector.
import { round } from "../look-facts.mjs";
import { sharedGlass } from "./bars.mjs";
import { placed, unmeasured } from "./shared.mjs";

const HIDDEN = "split-view.hidden-sidebar";
const at = (...values) => values.map(round).join(" ");

/// A box with round corners, drawn one way around or, to cut it out of another, the other way.
function box(x, y, width, height, radius, isCut = false) {
  const [across, down] = [width - 2 * radius, height - 2 * radius];
  const corner = (dx, dy) => `a${at(radius, radius)} 0 0 ${isCut ? 0 : 1} ${at(dx, dy)}`;
  const sides = isCut
    ? [`M${at(x + radius, y)}`, corner(-radius, radius), `v${at(down)}`, corner(radius, radius), `h${at(across)}`, corner(radius, -radius), `v${at(-down)}`, corner(-radius, -radius)]
    : [`M${at(x + radius, y)}`, `h${at(across)}`, corner(radius, radius), `v${at(down)}`, corner(-radius, radius), `h${at(-across)}`, corner(-radius, -radius), `v${at(-down)}`, corner(radius, -radius)];
  return `${sides.join("")}Z`;
}

/// A window with a narrow part that has three short lines, from plain boxes in the measured one.
export function sidebarMark({ width, height }) {
  const [line, outer, inner] = [1.75, 5, 3.4];
  const wall = width * 0.36;
  const inside = box(line, line, width - 2 * line, height - 2 * line, inner, true);
  const divider = `M${at(wall - line / 2, line)}h${at(line)}v${at(height - 2 * line)}h${at(-line)}Z`;
  const lines = [5.4, 8.25, 11.15].map((y) => box(3.2, y - 0.6, 3.7, 1.2, 0.6)).join("");
  return { viewBox: `0 0 ${at(width, height)}`, d: box(0, 0, width, height, outer) + inside + divider + lines, source: "drawn" };
}

/// The button that brings a hidden sidebar back, on glass over the start of the page.
function sidebarButton(facts) {
  const mark = facts.probe(HIDDEN, "mark");
  const { surface } = sharedGlass(facts);
  const size = surface.height;
  // As far from the top as from the side; the picture stands a point under the middle.
  const left = Math.round(mark.x + mark.width / 2 - size / 2);
  return {
    name: "sidebar-button",
    source: "catalyst",
    only: ["has:hiddenSidebar"],
    style: { position: "absolute", left, top: left, width: size, color: "$barButton", ...surface },
    parts: [placed(facts, "sidebar-columns", mark, sidebarMark(mark), { x: left, y: left })],
  };
}

/// A split view. Under Mac Catalyst it takes a Mac-like appearance (Human Interface
/// Guidelines, Mac Catalyst), so its column is Catalyst's: the detail starts where the
/// host measured it in every window width.
export function splitView(facts) {
  const widths = ["split-view.1024", "split-view.1366"].map((id) => facts.probe(id, "detail").x);
  if (new Set(widths).size !== 1) throw new Error(`the sidebar column differs: ${widths}`);
  const glass = facts.probe("split-view.1024", "sidebar");
  const inspectors = ["split-view.inspector", "split-view.inspector.wide"].map((id) => facts.probe(id, "inspector").width);
  if (new Set(inspectors).size !== 1) throw new Error(`the inspector differs: ${inspectors}`);
  return {
    source: "split",
    open: [
      { if: ["slot:title"], what: "The title and the buttons of a page in a column of the older NavigationView" },
      { if: ["slot:pane"], what: `The sidebar's glass, which floats ${glass.x} inside its column, and its button that hides it` },
      unmeasured("The sidebar's width in windows narrower than 1024", "slot:pane"),
      unmeasured("The inspector in windows narrower than 1024, where UIKit shows it as a sheet", "slot:trailing-pane"),
    ],
    root: {
      name: "view",
      style: { position: "relative", width: "fill", height: "fill", background: "$systemBackground" },
      parts: [
        { name: "sidebar", source: "catalyst", only: ["slot:pane"], style: { direction: "column", width: widths[0] }, slot: "pane" },
        { name: "content", style: { direction: "column", grow: 1, shrink: 1 }, slot: "content" },
        { name: "inspector", source: "measured", only: ["slot:trailing-pane"], style: { direction: "column", shrink: 0, width: inspectors[0] }, slot: "trailing-pane" },
        sidebarButton(facts),
      ],
    },
  };
}
