// SwiftUI containers of a few parts: the labeled value, the icon label, the menu picker, the
// control group and the split view. Their gaps and sizes come from where the host's pictures
// show ink: `segments` are the runs of ink along one row.
import { IN_BAR, sharedGlass } from "./bars.mjs";
import { text, unmeasured } from "./shared.mjs";

const ink = (facts, id) => facts.case(id).scenes.light.ink;
const segments = (facts, id) => facts.probe(id, "segments");

/// The space between the first two runs of ink.
const gapOf = (facts, id) => {
  const [first, second] = segments(facts, id);
  return second[0] - first[0] - first[1];
};

export function labeledValue(facts) {
  return {
    source: "labeled",
    open: [unmeasured("How the parts spread in a row wider than they are")],
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", gap: gapOf(facts, "labeled-value"), color: "$label" },
      parts: [text("label", "label"), text("content", "content", { color: "$secondaryLabel" })],
    },
  };
}

export function iconLabel(facts) {
  return {
    source: "iconLabel",
    open: [unmeasured("The box a system image gets as the icon")],
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", gap: gapOf(facts, "icon-label"), color: "$label" },
      parts: [{ name: "icon", slot: "icon" }, text("label", "label"), text("content", "content")],
    },
  };
}

/// A menu picker: its title, then the up and down chevrons, placed from the ink of the
/// picker against the ink of its title and its arrows drawn alone.
export function menuPicker(facts) {
  const picker = facts.frame("drop-down-list");
  const whole = ink(facts, "drop-down-list");
  const title = { frame: facts.frame("drop-down-list.title"), ink: ink(facts, "drop-down-list.title") };
  const arrows = { frame: facts.frame("drop-down-list.arrows"), ink: ink(facts, "drop-down-list.arrows") };
  const start = whole.x - title.ink.x;
  const arrowsStart = whole.x + whole.width - (arrows.ink.x + arrows.ink.width);
  const chevron = { width: arrows.ink.width, height: arrows.ink.height / 2 };
  return {
    source: "picker",
    open: [
      { what: "The outline of chevron.up.chevron.down; an equivalent simple shape is drawn in its measured ink box" },
      unmeasured("The height at other text sizes"),
    ],
    root: {
      name: "button",
      source: "measured",
      style: {
        alignItems: "center",
        height: picker.height,
        paddingStart: start,
        paddingEnd: picker.width - arrowsStart - arrows.frame.width,
        gap: arrowsStart - start - title.frame.width,
        color: "$tint",
      },
      when: [{ if: ["disabled"], style: { color: "$tertiaryLabel" } }],
      parts: [
        text("text", "text"),
        text("content", "content"),
        text("label", "label"),
        {
          name: "arrows",
          style: { direction: "column", alignItems: "center", justifyContent: "center", ...arrows.frame },
          parts: [
            { name: "up", style: chevron, glyph: "chevronUp" },
            { name: "down", style: chevron, glyph: "chevronDown" },
          ],
        },
      ],
    },
  };
}

/// Buttons side by side: on one capsule of glass in a bar, or `apart`.
export function controlGroup(facts) {
  const { surface, space } = sharedGlass(facts);
  return {
    source: "group",
    hands: [`number:${IN_BAR}`],
    root: {
      name: "row",
      style: { alignItems: "center" },
      when: [{ if: ["variant:bar"], style: surface }],
      parts: [
        {
          name: "content",
          style: { alignItems: "center" },
          when: [
            { if: ["variant:bar"], style: { gap: space } },
            { if: ["variant:apart"], style: { gap: gapOf(facts, "button-group.apart.blocks") } },
          ],
          slot: "content",
        },
      ],
    },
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
      { what: `The sidebar's glass, which floats ${glass.x} inside its column` },
      unmeasured("The sidebar's width in windows narrower than 1024"),
      unmeasured("The inspector in windows narrower than 1024, where UIKit shows it as a sheet", "slot:trailing-pane"),
    ],
    root: {
      name: "view",
      style: { width: "fill", height: "fill", background: "$systemBackground" },
      parts: [
        { name: "sidebar", source: "catalyst", only: ["slot:pane"], style: { direction: "column", width: widths[0] }, slot: "pane" },
        { name: "content", style: { direction: "column", grow: 1, shrink: 1 }, slot: "content" },
        { name: "inspector", source: "measured", only: ["slot:trailing-pane"], style: { direction: "column", shrink: 0, width: inspectors[0] }, slot: "trailing-pane" },
      ],
    },
  };
}
