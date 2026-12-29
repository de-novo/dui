// The actions of a table row, which a swipe uncovers: a pill for each, all as wide.
import { round } from "../../../target/look-tools/look-facts.cjs";

const id = (part = "") => ["swipe-actions", part].filter(Boolean).join("-");
const parts = (facts, part) => facts.case(id(part)).parts;
const CONTINUOUS = Object.fromEntries(["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map((at) => [`corner${at}Shape`, "continuous"]));
/// The color that the app gave the action, or the one of its style.
const chosen = (color) => ({ author: "accentColor", else: color });
const HALVES = { kind: "tracks", tracks: [{ fr: 1 }, { fr: 1 }] };

/// In a row this high, the title of an action with a picture stands under it.
const BELOW = "!less:row-height=51";
const BESIDE = ["slot:icon", "less:row-height=51"];
const UNDER = ["slot:icon", BELOW];

/// The buttons share what they ask for together, so each asks for all of it and yields the same.
export function swipeActions() {
  return {
    source: "swipe",
    hands: ["number:row-height"],
    root: {
      name: "actions",
      source: "measured",
      style: { height: "fill", overflow: "hidden" },
      parts: [
        {
          name: "action",
          repeat: "slot:content",
          style: { width: "100%", minWidth: 0, shrink: 1, height: "fill" },
          parts: [{ name: "content", style: { width: "fill", height: "fill" }, slot: "item" }],
        },
      ],
    },
  };
}

export function swipeAction(facts) {
  const [low, high] = ["low", "higher"].map((name) => parts(facts, name).pills[0].height);
  const { pills, labels } = parts(facts);
  const below = parts(facts, "icon-below");
  const picture = facts.probe(id("icon-short"), "picture").width / parts(facts, "icon-short").pills[0].height;
  const { font, frame } = labels[0];
  // The label's own field keeps 2 points beside its text, and the button 2 more.
  const pad = 4;
  const label = { whiteSpace: "nowrap", paddingX: pad, fontSize: font.pointSize, lineHeight: frame.height };
  /// A button asks for twice the width of its label, so the label is as wide as one of two halves
  /// and stands half of itself further on.
  const halves = (name, only, { outer, ...style } = {}, more = []) => ({
    name,
    source: "measured",
    only,
    style: { display: "grid", gridTemplateColumns: HALVES, shrink: 0, height: "fill", ...outer },
    parts: [{ name: `${name}-label`, style: { position: "relative", left: "50%", height: "fill", alignItems: "center", justifyContent: "center", ...label, ...style }, parts: [...more, { name: `${name}-text`, slot: "label" }] }],
  });
  const icon = { name: "icon", source: "measured", style: { height: `${round(picture * 100)}%`, aspectRatio: 1 }, slot: "icon" };
  return {
    source: "swipe",
    defaults: { "row-height": 24 },
    root: {
      name: "action",
      source: "measured",
      style: { width: "fill", height: "fill", direction: "column", alignItems: "stretch", justifyContent: "center", paddingX: pills[0].x, paddingY: pills[0].y, color: "#ffffff" },
      when: [{ if: UNDER, style: { paddingY: 0 } }],
      parts: [
        {
          name: "pill",
          source: "measured",
          style: { position: "relative", grow: 1, shrink: 0, flexBasis: 0, minHeight: low, maxHeight: high, minWidth: low, alignItems: "stretch", justifyContent: "center", borderRadius: high / 2, ...CONTINUOUS, background: chosen(facts.color("swipeAction", id(), "fill")) },
          when: [
            { if: ["variant:destructive"], style: { background: chosen(facts.color("swipeActionDestructive", id("leading"), "fill")) } },
            { if: UNDER, style: { grow: 0, shrink: 0, flexBasis: "auto", height: high, minWidth: high, alignItems: "center" } },
          ],
          parts: [
            { name: "room", only: BESIDE, style: { height: "fill", aspectRatio: 1, shrink: 0 } },
            halves("beside", ["less:row-height=51"], {}, [
              { name: "picture", only: ["slot:icon"], style: { position: "absolute", right: "100%", top: 0, bottom: 0, aspectRatio: 1, alignItems: "center", justifyContent: "center" }, parts: [icon] },
            ]),
            halves("alone", ["!slot:icon", BELOW], {}),
            { ...icon, only: UNDER },
          ],
        },
        halves("under", UNDER, { color: "$secondaryLabel", outer: { height: frame.height, alignSelf: "center", marginTop: below.labels[0].frame.y - below.pills[0].y - below.pills[0].height } }),
      ],
    },
  };
}

/// A row whose actions a swipe uncovers. They stand `edge` from its end and move what the row holds
/// aside by as much as they are wide.
export function withSwipeActions(look, facts) {
  const { edge } = parts(facts);
  const { parts: cells, style } = look.root;
  const held = {
    name: "held",
    style: { width: "100%", shrink: 0, height: "fill", alignItems: "center" },
    parts: cells,
  };
  const uncovered = (side, slot) => ({
    name: `swiped-${slot}`,
    source: "measured",
    only: [`slot:${slot}`],
    style: { position: "absolute", inset: 0, direction: side === "right" ? "row-reverse" : "row", overflow: "hidden" },
    parts: [{ name: slot, style: { position: "relative", [side]: edge, height: "fill", shrink: 0 }, use: { kind: "swipe-actions", shared: ["row-height"], slots: { content: slot } } }, held],
  });
  style.position = "relative";
  look.open = [...(look.open ?? []), { if: ["selected", "slot:leading-actions|trailing-actions"], what: "How the fill of a selected row moves with its cells" }];
  // A row that is swiped holds its cells there, and none are left for the parts after it.
  look.root.parts = [uncovered("left", "leading-actions"), uncovered("right", "trailing-actions"), ...cells];
  return look;
}
