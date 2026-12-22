// Dividers, boxes, rows and windows.
import { round, sized } from "./facts.mjs";
import { INACTIVE, plain, text, without } from "./shared.mjs";

/// A separator box: one line in the separator color, inside its alignment insets.
export function divider(facts) {
  const line = facts.probe("divider", "line");
  const frame = facts.frame("divider");
  return {
    source: "box",
    root: {
      name: "divider",
      style: { width: "fill", height: frame.height },
      parts: [
        {
          name: "line",
          source: "measured",
          style: { position: "absolute", left: 0, right: 0, top: line.y, height: line.height, background: "$separator" },
        },
      ],
    },
  };
}

/// A table row: AppKit fills a selected row with the selected content color.
export function row(facts) {
  const frame = facts.frame("list-row");
  return {
    source: "row",
    open: [INACTIVE],
    root: {
      name: "row",
      style: { alignItems: "center", width: "fill", minHeight: frame.height, color: "$label" },
      when: [{ if: ["selected"], style: { background: "$selectedContent" } }],
      parts: [text("content", "content")],
    },
  };
}

export function window() {
  return {
    source: "window",
    open: [{ what: "The title bar, its buttons and the window shadow" }],
    root: {
      name: "window",
      style: { direction: "column", background: "$window", color: "$label" },
      parts: [{ name: "content", style: { direction: "column" }, slot: "content" }],
    },
  };
}


/// A box with a title: the title above a filled, rounded content area. AppKit gives the
/// title's rect and font and the area's rect.
export function groupBox(facts) {
  const { parts } = facts.case("group-box");
  const area = facts.probe("group-box", "area");
  return {
    source: "box",
    root: {
      name: "box",
      style: { direction: "column", color: "$label" },
      parts: [
        {
          name: "title",
          style: { whiteSpace: "nowrap", fontSize: parts.titleFont.pointSize, paddingX: parts.titleRect.x, height: area.y },
          slot: "title",
        },
        {
          name: "area",
          source: "measured",
          style: {
            direction: "column",
            background: facts.color("boxFill", "group-box", "fill"),
            borderRadius: facts.probe("group-box", "corner"),
            padding: parts.contentViewMargins.width,
            minHeight: area.height,
          },
          slot: "content",
        },
      ],
    },
  };
}
