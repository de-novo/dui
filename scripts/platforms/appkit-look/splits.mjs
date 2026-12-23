// Split views: the dividers between panes, and the panes of a split view controller, whose
// sidebar floats on glass and whose inspector ends the row behind a line.
import { round } from "./facts.mjs";
import { shadowOf } from "../soft-shadow.mjs";

const id = (name) => `split-view-${name}`;
const divider = (style) => `split-view.${style}`;
const STACKED = "has:stacked";

/// The shadow under a sheet of glass, from the darkness above and below that of a sidebar.
export function glassShadow(facts) {
  const glass = facts.probe(id("sidebar"), "glass");
  const { points, scenes } = facts.case(id("sidebar"));
  const dark = (name) => 1 - parseInt(scenes.light.measured[name].slice(1, 3), 16) / 255;
  const profile = Object.entries(points).filter(([name]) => name.startsWith("shadow")).map(([name, { y }]) => ({ y, dark: dark(name) }));
  const { down, blur, alpha } = shadowOf(profile, { top: glass.y - 1, bottom: glass.y + glass.height + 1 });
  return `0px ${down}px ${blur}px 0px #000000${Math.round(alpha * 255).toString(16).padStart(2, "0")}`;
}

/// The radius of the round corners among the four of a measured box. The flat picture of a
/// dark inactive window has no light or shadow at the edge.
export function corner(facts, from, probe, count, scheme = "dark-inactive") {
  const { width, height, area } = facts.probe(from, probe, scheme);
  return round(Math.sqrt((width * height - area) / (count * (1 - Math.PI / 4))));
}

/// The light along an edge of glass: two rings, each half a point wide.
export const rings = (outer, inner) => `inset 0px 0px 0px 0.5px ${outer}, inset 0px 0px 0px 1px ${inner}`;

/// The glass a sidebar stands on, inset from the edges of its window.
export function sidebarGlass(facts) {
  const glass = facts.probe(id("sidebar"), "glass");
  const inset = glass.x - 1;
  const [fill, outer, inner] = [["Fill", "glass", "color"], ["Rim", "rim"], ["RimInner", "rimInner"]].map(([name, probe, field]) => facts.color(`sidebarGlass${name}`, id("sidebar"), probe, field));
  return {
    inset,
    style: { background: fill, borderRadius: corner(facts, id("sidebar"), "box", 2), boxShadow: `${rings(outer, inner)}, ${glassShadow(facts)}` },
    when: [{ if: ["inactive"], style: { boxShadow: "none" } }],
  };
}

const layer = (angle, stops) => ({
  kind: "fillLayers",
  layers: [{ paint: { kind: "linearGradient", angle, stops: stops.map(([color, at]) => ({ color, start: { value: at, unit: "percent" } })) } }],
});

/// The bar of a pane splitter: a line of two halves at each side and a soft slope between them.
/// AppKit turns the colors around in a dark window when the bar lies.
function splitter(facts) {
  const own = divider("pane-splitter");
  const names = { start: "Start", afterStart: "AfterStart", innerStart: "InnerStart", innerEnd: "InnerEnd", beforeEnd: "BeforeEnd", end: "End" };
  const colors = (token, from) => Object.entries(names).map(([probe, name]) => facts.color(`${token}${name}`, from, probe));
  const stops = ([start, after, inner, outer, before, end]) => [[start, 0], [start, 5], [after, 5], [after, 10], [inner, 10], [outer, 90], [before, 90], [before, 95], [end, 95], [end, 100]];
  return {
    upright: { fillLayers: layer(90, stops(colors("splitter", own))) },
    lying: { fillLayers: layer(180, stops(colors("lyingSplitter", `${own}-stacked`))) },
  };
}

/// What stands between two panes.
function between(facts) {
  const thick = 9;
  const dot = facts.probe(divider("thick"), "divider");
  const slope = splitter(facts);
  const bar = ["variant:pane-splitter"];
  return {
    name: "divider",
    source: "measured",
    only: ["!first"],
    style: { alignSelf: "stretch", shrink: 0, width: 1, alignItems: "center", justifyContent: "center", background: facts.color("paneDivider", divider("thin"), "divider", "color") },
    when: [
      { if: [STACKED], style: { width: "auto", height: 1 } },
      { if: ["variant:thick"], style: { width: thick, background: "#00000000" } },
      { if: ["variant:thick", STACKED], style: { width: "auto", height: thick } },
      { if: bar, style: { width: thick + 1, background: "#00000000", ...slope.upright } },
      { if: [...bar, STACKED], style: { width: "auto", height: thick + 1, ...slope.lying } },
    ],
    parts: [
      {
        name: "dimple",
        source: "measured",
        only: ["variant:thick|pane-splitter"],
        style: { square: dot.width, borderRadius: dot.width / 2, background: facts.color("dimple", divider("thick"), "divider", "color") },
        when: [{ if: bar, style: { background: facts.color("splitterDimple", divider("pane-splitter"), "divider", "color") } }],
      },
    ],
  };
}

/// The pane of an inspector: its line, and the light along its own edge.
function inspector(facts) {
  const own = id("inspector");
  const color = (name, probe, field) => facts.color(`inspector${name}`, own, probe, field);
  return {
    name: "inspector",
    source: "measured",
    only: ["slot:inspector"],
    style: { alignSelf: "stretch", shrink: 0 },
    parts: [
      { name: "line", source: "measured", style: { width: 1, background: color("Line", "paneLine") } },
      {
        name: "pane",
        source: "measured",
        // The pane follows the corner of its window.
        style: { direction: "column", overflow: "hidden", borderTopRightRadius: corner(facts, own, "paneCorner", 1), background: color("Fill", "pane", "color"), boxShadow: rings(color("Rim", "paneRim"), color("RimInner", "paneRimInner")) },
        slot: "inspector",
        stretch: true,
      },
    ],
  };
}

export function splitView(facts) {
  const glass = sidebarGlass(facts);
  return {
    source: "splitView",
    plain: ["thin"],
    open: [
      { if: ["slot:pane|inspector"], what: "The glass of the sidebar and the inspector: the content behind it that shows through, and the light that grows along its rim" },
    ],
    root: {
      name: "view",
      style: { width: "fill", height: "fill", color: "$label" },
      parts: [
        {
          name: "sidebar",
          source: "measured",
          only: ["slot:pane"],
          style: { alignSelf: "stretch", shrink: 0, paddingTop: glass.inset, paddingBottom: glass.inset, paddingStart: glass.inset, position: "relative", zIndex: 1 },
          parts: [{ name: "glass", source: "measured", style: { direction: "column", overflow: "hidden", ...glass.style }, when: glass.when, slot: "pane", stretch: true }],
        },
        {
          name: "panes",
          style: { grow: 1, flexBasis: 0, minWidth: 0, alignSelf: "stretch" },
          when: [{ if: [STACKED], style: { direction: "column" } }],
          parts: [
            {
              name: "place",
              repeat: "slot:content",
              style: { alignSelf: "stretch", shrink: 1 },
              when: [
                { if: [STACKED], style: { direction: "column" } },
                { if: ["last"], style: { grow: 1 } },
              ],
              parts: [between(facts), { name: "pane", style: { direction: "column", grow: 1, alignSelf: "stretch" }, slot: "item", stretch: true }],
            },
          ],
        },
        inspector(facts),
      ],
    },
  };
}
