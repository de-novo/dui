// Alerts. AppKit answers where each text, button and picture of the panel stands; the pictures
// give the panel's fill, rim and corner.
import { glassEdge } from "./paint.mjs";
import { caution } from "./signs.mjs";

const below = ({ y, height }) => y + height;

/// The rects of one measured alert, from the top left of its panel.
function layout(facts, id) {
  const { labels, buttons, images } = facts.case(id).parts;
  const [title, note] = labels;
  const actions = buttons.filter(({ size }) => size === "large").map((button) => button.frame);
  const others = buttons.filter(({ size }) => size !== "large").map((button) => button.frame);
  return { title: title.frame, note: note.frame, font: title.font, actions, others, icon: images?.[0].frame };
}

/// The buttons: one or two share the width, the first at the trailing end; more of them stand
/// above each other.
function buttons({ note, actions: [leading, trailing] }, stacked) {
  const many = ["more:actions=2"];
  return {
    name: "actions",
    only: ["slot:actions"],
    style: { direction: "row-reverse", alignSelf: "stretch", gap: trailing.x - leading.x - leading.width, marginTop: leading.y - below(note) },
    when: [{ if: many, style: { direction: "column", gap: stacked.actions[1].y - below(stacked.actions[0]) } }],
    parts: [
      {
        name: "action",
        style: { direction: "column", grow: 1, flexBasis: 0, minWidth: 0 },
        when: [{ if: many, style: { grow: 0, flexBasis: "auto" } }],
        repeat: "slot:actions",
        slot: "item",
        stretch: true,
      },
    ],
  };
}

/// The picture above the texts. A critical alert draws it small, over the trailing bottom
/// corner of the caution sign.
function picture({ icon, title }, critical) {
  const critically = ["variant:critical"];
  return {
    name: "icon",
    only: ["slot:icon"],
    style: { square: icon.width, marginBottom: title.y - below(icon) },
    parts: [
      caution,
      {
        name: "image",
        source: "measured",
        style: { position: "absolute", left: 0, top: 0, square: icon.width, alignItems: "center", justifyContent: "center" },
        when: [{ if: critically, style: { left: Math.round(critical.x - icon.x), top: Math.round(critical.y - icon.y), square: Math.round(critical.width) } }],
        slot: "icon",
      },
    ],
  };
}

/// The glass of an alert of SwiftUI, which has no picture. A panel lower than about 180 points
/// is a shade lighter in the dark, the more the lower it is, and lit from two corners; a higher
/// one is lit alike all round.
function lowGlass(facts) {
  const low = ["!slot:icon", "!has:app-icon", "!slot:content", "!more:actions=2"];
  const lit = (token, id) => ({ background: facts.color(`${token}Fill`, id, "fill"), ...glassEdge(facts, token, id, "fill", "rim") });
  return {
    low,
    when: [
      { if: low, style: lit("lowAlert", "alert-dialog-swiftui") },
      { if: [...low, "!slot:text"], style: lit("lowestAlert", "alert-dialog-swiftui-destructive") },
    ],
  };
}

export function alert(facts) {
  const { low, when: glass } = lowGlass(facts);
  const plain = layout(facts, "alert-dialog");
  const stacked = layout(facts, "alert-dialog-stacked");
  const beside = layout(facts, "alert-dialog-suppression");
  const { frame } = facts.case("alert-dialog").geometry;
  const { icon, title, note, font, actions } = plain;
  const [button] = actions;
  const side = button.x;
  const start = (x) => ({ if: ["slot:suppression"], style: { alignSelf: "start", marginStart: x - side } });
  const words = { whiteSpace: "normal", maxWidth: title.width, lineHeight: title.height };
  const space = { ...picture(plain, icon), parts: [caution] };
  return {
    source: "alert",
    plain: ["regular"],
    open: [
      { what: "The glass of the panel: the blurred window behind it, the light that fades over its rim, and the shadow of the window" },
      { what: "The continuous (superellipse) corner; a round corner is drawn" },
      { if: ["slot:actions"], what: "A button on the glass is a shade darker than on a window" },
      { what: "The icon and the title stand at the leading side when a text is longer than one line, and long button titles stand above each other" },
      { if: ["has:app-icon", "!slot:icon"], what: "The icon of the application, which the app's bundle holds" },
      { if: ["variant:critical", "!slot:icon", "!has:app-icon"], what: "The icon of the application, which the app's bundle holds" },
    ],
    root: {
      name: "panel",
      source: "measured",
      style: {
        direction: "column",
        alignItems: "center",
        minWidth: frame.width,
        maxWidth: frame.width,
        paddingTop: icon.y,
        paddingX: side,
        paddingBottom: frame.height - below(button),
        color: "$controlText",
        background: facts.color("alertFill", "alert-dialog", "fill"),
        borderRadius: 26,
      },
      when: [{ if: ["slot:content"], style: { maxWidth: "none" } }, ...glass],
      parts: [
        {
          name: "rim",
          source: "measured",
          style: { inset: 0, border: 0.5, borderColor: facts.color("alertRim", "alert-dialog", "rim"), borderRadius: 26 },
          when: [{ if: low, style: { display: "none" } }],
        },
        { ...picture(plain, facts.probe("alert-dialog.critical", "icon")), when: [start(beside.icon.x)] },
        { ...space, name: "app-icon", only: ["!slot:icon", "has:app-icon"] },
        { ...space, name: "sign", only: ["!slot:icon", "!has:app-icon", "variant:critical"] },
        { name: "title", style: { ...words, fontWeight: font.weight, fontSize: font.pointSize }, when: [start(beside.title.x)], slot: "title" },
        { name: "text", style: { ...words, marginTop: note.y - below(title) }, when: [start(beside.note.x)], slot: "text" },
        { name: "content", style: { direction: "column", marginTop: button.y - below(note) }, slot: "content" },
        {
          name: "suppression",
          style: { alignSelf: "start", marginStart: beside.others[0].x - side, marginTop: beside.others[0].y - below(beside.note) },
          slot: "suppression",
        },
        buttons(plain, stacked),
      ],
    },
  };
}
