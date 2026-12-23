// Dividers, boxes, rows and windows.
import { text } from "./shared.mjs";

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

/// A table row: AppKit fills a selected row with the selected content color, inset from the
/// row's sides with round corners. The ink of the selected picture gives the inset. The corner
/// is read in the dark scene: in the light one the white label lies on the corner's square,
/// where it reads as uncovered.
export function row(facts) {
  const frame = facts.frame("list-row");
  const ink = facts.case("list-row-selected").scenes.light.ink;
  return {
    source: "row",
    root: {
      name: "row",
      style: { position: "relative", alignItems: "center", width: "fill", minHeight: frame.height, color: "$label" },
      // The pictures show the label in the color on the accent while the row is selected in
      // the active window, and in the label color in an inactive one.
      when: [
        { if: ["selected"], style: { color: "$onAccent" } },
        { if: ["selected", "inactive"], style: { color: "$label" } },
      ],
      parts: [
        {
          name: "selection",
          source: "measured",
          only: ["selected"],
          style: {
            position: "absolute",
            top: ink.y,
            height: ink.height,
            left: ink.x,
            right: frame.width - ink.x - ink.width,
            background: "$selectedContent",
            borderRadius: facts.probe("list-row-selected", "corner", "dark"),
          },
        },
        { ...text("content", "content"), style: { whiteSpace: "nowrap", position: "relative" } },
      ],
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
          // The title cell keeps an inset inside the title rect, which the host reads from the
          // picture.
          source: "measured",
          style: {
            whiteSpace: "nowrap",
            fontSize: parts.titleFont.pointSize,
            paddingStart: facts.text("group-box")?.x ?? parts.titleRect.x,
            paddingEnd: parts.titleRect.x,
            height: area.y,
          },
          slot: "title",
        },
        // The area is there without content too; the content goes inside it.
        {
          name: "area",
          source: "measured",
          style: {
            direction: "column",
            grow: 1,
            background: facts.color("boxFill", "group-box", "fill"),
            borderRadius: facts.probe("group-box", "corner"),
            padding: parts.contentViewMargins.width,
            minHeight: area.height,
          },
          parts: [{ name: "content", style: { direction: "column" }, slot: "content" }],
        },
      ],
    },
  };
}
