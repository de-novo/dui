// The alert of UIAlertController, and the sheet of actions, which iOS 26 shows on the same panel in
// the middle of the screen. The texts and their places are the labels' answers; the panel, the
// buttons and the dimmed page behind them come from the pictures of a simulated iPhone.
import { round } from "../look-facts.mjs";
import { apart, byte, film, font, label, opacity, seen, text, tinted, veil } from "./shared.mjs";
import { bent, floats, rim } from "./sheets.mjs";

const [WHOLE, MANY, DESTRUCTIVE, PREFERRED, TITLE] = ["alert", "alert-many", "alert-destructive", "alert-preferred", "alert-title"];
const ASKED = "confirmation-dialog";
const [DISABLED, OFF] = ["alert-disabled", "alert-preferred-disabled"];
/// The continuous corner of the panel, which stays within half a point of the pictures.
const CORNER = 34;
const SHADOW = floats("19");
/// The shadow of a question, the same on all its sides: 21 of 255 next to it, 11 at 40 points, 4 at 80.
const WIDE_SHADOW = "0px 0px 120px 0px #0000002d";
const TWO = ["more:actions=1", "!more:actions=2"];
const end = ({ y, height }) => y + height;
const middle = ({ y, height }) => y + height / 2;

/// The buttons of a panel: their height, the space between them and the space around them.
function rows(facts) {
  const [one, two] = ["One", "Two"].map((words) => middle(label(facts, MANY, words).frame));
  // The end of a button says where it starts, and its middle how high it is.
  const [{ x }, { height }] = ["button", "tall"].map((name) => facts.probe(MANY, name));
  return { height, side: x, gap: round(two - one - height), top: (id, words) => round(middle(label(facts, id, words).frame) - height / 2) };
}

/// The glass of the panel, from the dimmed page under an alert and the white page under a question.
const glass = (facts) =>
  film(facts, "alertSurface", [
    { id: WHOLE, name: "surface", under: ["#cccccc", "#000000"] },
    { id: ASKED, name: "surface", under: ["#ffffff", "#ffffff"] },
  ]);
/// The black or white that lies over the glass as a button. The question shows the same.
function fill(facts) {
  const over = ([color, scheme]) => [scheme, `${color}${byte(255 * opacity(color, seen(facts, WHOLE, "button", scheme), seen(facts, WHOLE, "surface", scheme)))}`];
  facts.add("alertButton", { ...Object.fromEntries([["#000000", "light"], ["#ffffff", "dark"]].map(over)), source: "measured" });
  return "$alertButton";
}

/// The arrow from a question to the view that asks it, `POINTS` high.
const [BROAD, POINTS] = [27, 13];
const ARROW = { viewBox: `0 0 ${BROAD} ${POINTS}`, d: "M0 0C2.6 0 3.9 1.9 5 3.3L11.7 11.9C12.7 13.2 14.3 13.2 15.3 11.9L22 3.3C23.1 1.9 24.4 0 27 0Z" };
function arrow(facts) {
  facts.glyph("questionArrow", { ...ARROW, source: "drawn" });
  return { name: "arrow", only: ["has:anchored"], glyph: "questionArrow", style: { position: "absolute", top: "100%", left: "50%", marginStart: -BROAD / 2, width: BROAD, height: POINTS, color: glass(facts) } };
}

/// A panel with a title, a text and buttons: one under the other, or `beside` each other when
/// there are two.
function panel(facts, { beside }) {
  const { width, height } = facts.frame(WHOLE);
  const [title, message] = ["Title", "Message"].map((words) => label(facts, WHOLE, words));
  const { side, gap, top, height: button } = rows(facts);
  const first = top(WHOLE, "OK");
  const alone = label(facts, TITLE, "Title");
  const words = (one, token, name) => ({ ...font(one), lineHeight: one.frame.height, color: apart(facts, token, WHOLE, `words.${name}`, "color") });
  return {
    name: "surface",
    style: {
      position: "relative", direction: "column", width, ...bent(CORNER), overflow: "hidden", color: "$label", paddingTop: title.frame.y, paddingBottom: round(height - first - button),
      background: glass(facts), boxShadow: `${rim(facts, "alertRim", WHOLE)}, ${SHADOW}`,
    },
    when: beside ? [] : [{ if: ["has:anchored"], style: { width: facts.frame(ASKED).width, boxShadow: `${rim(facts, "questionRim", ASKED)}, ${WIDE_SHADOW}` } }],
    parts: [
      {
        name: "head",
        only: ["slot:title|text|content"],
        style: { direction: "column", marginStart: title.frame.x, marginEnd: round(width - title.frame.x - title.frame.width) },
        parts: [
          {
            name: "title",
            style: words(title, "alertTitle", "title"),
            // A title without a text stands in the middle, in lighter letters.
            when: [{ if: ["!slot:text|content"], style: { ...font(alone), justifyContent: "center", textAlign: "center" } }],
            slot: "title",
          },
          {
            name: "text",
            style: { ...words(message, "alertMessage", "message"), marginTop: round(message.frame.y - end(title.frame)) },
            ...(beside ? {} : { when: [{ if: ["has:anchored"], style: { color: apart(facts, "questionMessage", ASKED, "words.message", "color") } }] }),
            slot: "text",
          },
          { name: "content", style: { direction: "column", marginTop: round(message.frame.y - end(title.frame)) }, slot: "content" },
        ],
      },
      {
        name: "actions",
        only: ["slot:actions"],
        style: { direction: "column", marginTop: round(top(TITLE, "OK") - end(alone.frame)), marginX: side, gap },
        when: [
          { if: ["slot:text|content"], style: { marginTop: round(first - end(message.frame)) } },
          ...(beside ? [{ if: TWO, style: { direction: "row" } }] : []),
        ],
        slot: "actions",
      },
    ],
  };
}

const over = (facts, options) => ({
  source: "alert",
  open: [
    { what: "How far the glass of the panel blurs what is behind it: the pictures have an even page there" },
    ...(options.beside ? [] : [{ if: ["has:anchored"], what: "The shadow of a bubble of another size: iOS draws the same one next to each" }]),
    ...(options.beside ? [{ if: TWO, what: "Two actions of which one is too wide for its half: iOS puts them under each other, with the one that cancels last" }] : []),
  ],
  root: {
    name: "alert",
    source: "measured",
    style: { position: "relative" },
    // The arrow stands between the panel and the view that asks.
    when: options.beside ? [] : [{ if: ["has:anchored"], style: { marginBottom: POINTS } }],
    parts: [{ name: "scrim", only: ["!has:anchored"], style: { position: "fixed", left: 0, top: 0, right: 0, bottom: 0, background: veil(facts, "sheetScrim", "sheet-swiftui-medium", "scrim") } }, panel(facts, options), ...(options.beside ? [] : [arrow(facts)])],
  },
});

export const alertDialog = (facts) => over(facts, { beside: true });
export const actionSheet = (facts) => over(facts, { beside: false });

export function alertAction(facts) {
  const { height } = rows(facts);
  const own = (token, id, name, field) => apart(facts, token, id, name, field);
  return {
    source: "alert",
    root: {
      name: "action",
      source: "measured",
      style: {
        alignItems: "center", justifyContent: "center", width: "fill", minWidth: 0, shrink: 1, height, ...bent(height / 2), whiteSpace: "nowrap", background: fill(facts), color: "$label",
        ...font(label(facts, WHOLE, "OK")),
      },
      when: [
        { if: ["variant:destructive"], style: { color: own("alertDestructive", DESTRUCTIVE, "words.delete", "color") } },
        { if: ["variant:preferred"], style: { ...font(label(facts, PREFERRED, "OK")), background: tinted(facts, "alertPreferredFill", PREFERRED, "preferred"), color: own("alertPreferred", PREFERRED, "words.ok", "color") } },
        { if: ["disabled"], style: { color: own("alertActionDisabled", DISABLED, "words.cancel", "color") } },
        { if: ["variant:destructive", "disabled"], style: { color: own("alertDestructiveDisabled", DISABLED, "words.delete", "color") } },
        { if: ["variant:preferred", "disabled"], style: { background: own("alertPreferredFillDisabled", OFF, "preferred"), color: own("alertPreferredDisabled", OFF, "words.ok", "color") } },
      ],
      parts: [text("label", "label"), text("content", "content")],
    },
  };
}
