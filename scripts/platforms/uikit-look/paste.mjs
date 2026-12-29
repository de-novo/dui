// The button that pastes (UIPasteControl). Another process draws it, so its places and colors come
// from the pictures of a simulated iPhone; the shares of its corners are UIKit's answers.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { pasteMark } from "./paste-mark.mjs";
import { chosen, opacity, seen } from "./shared.mjs";

const [WHOLE, ICON, LABEL, OFF, UPRIGHT] = ["paste-button", "paste-button-icon", "paste-button-label", "paste-button-disabled", "paste-button-top"];
/// How round UIKit makes the corners of a button, as a share of its height. Without a setting they are
/// medium.
const MEDIUM = 0.175;
const CORNERS = { "small-corners": 0.125, "large-corners": 0.25, capsule: 0.5 };
/// The icon stands before the words.
const BEFORE = ["!variant:trailing|top|bottom", "!has:label-only|icon-only"];
/// The room beside and above what the button shows.
const [SIDE, ABOVE] = [12, 7];
/// How far before their room the words start: after the icon, and where they come first.
const EARLY = { after: 0.13, first: 0.47 };
const early = (by) => ({ marginStart: -by, marginEnd: by });

/// The corners of a button of one height; `only` names what else it needs.
const corners = (height, ...only) => [
  ...(only.length ? [{ if: only, style: { borderRadius: round(MEDIUM * height) } }] : []),
  ...Object.entries(CORNERS).map(([name, share]) => ({ if: [...only, `has:${name}`], style: { borderRadius: round(share * height) } })),
];

export function pasteButton(facts) {
  const { height, width } = facts.frame(WHOLE);
  const [mark, room, upright] = [facts.probe(WHOLE, "icon"), facts.frame(ICON).width - 2 * SIDE, facts.frame(UPRIGHT).height];
  facts.glyph("paste", pasteMark());
  const line = round(height - 2 * ABOVE);
  // The icon in its room: before the words, and anywhere else.
  const put = (id) => {
    const before = facts.probe(id, "icon").x - SIDE;
    return { marginStart: round(before), marginEnd: round(room - before - mark.width) };
  };
  const gap = round(width - facts.frame(LABEL).width - room);
  const faded = opacity(seen(facts, WHOLE, "fill"), seen(facts, OFF, "fill"), "#ffffff");
  return {
    source: "paste",
    plain: ["leading"],
    open: [{ if: ["pressed"], what: "The button while it is touched: another process draws it, and nothing touches the simulated screen" }],
    root: {
      name: "button",
      source: "measured",
      style: {
        direction: "row", alignItems: "center", justifyContent: "center", gap, paddingTop: ABOVE, paddingBottom: ABOVE, paddingStart: SIDE, paddingEnd: SIDE,
        borderRadius: round(MEDIUM * height), background: chosen("accentColor", "$tint"), color: facts.color("pasteInk", WHOLE, "words.label", "color"),
      },
      when: [
        ...corners(height),
        { if: ["variant:trailing"], style: { direction: "row-reverse" } },
        { if: ["variant:top"], style: { direction: "column" } },
        { if: ["variant:bottom"], style: { direction: "column-reverse" } },
        ...corners(upright, "variant:top|bottom"),
        { if: ["has:square"], style: { borderRadius: 0 } },
        { if: ["has:square", "has:radius"], style: { borderRadius: { times: "radius" } } },
        { if: ["disabled"], style: { opacity: faded } },
      ],
      parts: [
        { name: "sign", only: ["!has:label-only"], style: { height: line, alignItems: "center", shrink: 0 }, parts: [{ name: "icon", glyph: "paste", style: { shrink: 0, width: mark.width, height: mark.height, ...put(ICON) }, when: [{ if: BEFORE, style: put(WHOLE) }] }] },
        { name: "label", only: ["!has:icon-only"], text: "Paste", style: { whiteSpace: "nowrap", ...early(EARLY.first) }, when: [{ if: BEFORE, style: early(EARLY.after) }] },
      ],
    },
  };
}
