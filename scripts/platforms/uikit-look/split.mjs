// A split view: the column of the sidebar, the page and the inspector.
import { round } from "../../../target/look-tools/look-facts.cjs";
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

/// The mark of a sidebar in its two sizes, read from the coverage of the pixels of an iPad
/// (`columns` and `tabs-top-sidebar` of ipad-panels), in points: where the outline starts in the box
/// of the ink, its size, line and corner; the middle and the line of the wall between the two parts;
/// and the short lines in the narrow part.
const MARKS = {
  bar: { x: 0, y: 0.22, width: 25.25, height: 19.78, line: 1.82, corner: 5, wall: { x: 9.2, line: 1.74 }, rows: { x: 3.83, width: 3.49, line: 1.2, at: [5.37, 8.26, 11.16] } },
  tabs: { x: 0.27, y: 0.03, width: 19.64, height: 14.94, line: 1.61, corner: 3.4, wall: { x: 7.62, line: 1.53 }, rows: { x: 2.88, width: 2.67, line: 1.05, at: [4.16, 6.37, 8.6] } },
};

/// A window with a narrow part that has three short lines, from plain boxes.
export function sidebarMark({ width, height }, size = "bar") {
  const { x, y, line, corner, wall, rows, ...outer } = MARKS[size];
  const [across, down] = [outer.width - 2 * line, outer.height - 2 * line];
  const inside = box(x + line, y + line, across, down, corner - line, true);
  const divider = `M${at(wall.x - wall.line / 2, y + line)}h${at(wall.line)}v${at(down)}h${at(-wall.line)}Z`;
  const lines = rows.at.map((middle) => box(rows.x, middle - rows.line / 2, rows.width, rows.line, rows.line / 2)).join("");
  return { viewBox: `0 0 ${at(width, height)}`, d: box(x, y, outer.width, outer.height, corner) + inside + divider + lines, source: "drawn" };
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
