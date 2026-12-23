// The tab bar of iOS 26: a glass capsule in the middle of the bar, with a capsule behind the
// chosen item. The places of the platter, the pictures and the texts are UIKit's answers; the
// colors and the chosen item's capsule come from the host's pictures.
import { round } from "../look-facts.mjs";
import { font, ink, label, pair, unmeasured } from "./shared.mjs";

const [THREE, PAIR] = ["tab-bar", "tab-bar.pair"];
const middle = ({ x, width }) => x + width / 2;

/// The capsule and the item it holds: neighbouring items overlap, so an item is wider than
/// the step from one to the next.
function sizes(facts) {
  const { platter } = facts.case(THREE).parts;
  const [first, second] = ["One", "Two"].map((words) => label(facts, THREE, words));
  const inset = facts.probe(THREE, "selected").y - platter.y;
  const width = round(2 * (middle(first.frame) - platter.x - inset));
  const step = round(middle(label(facts, PAIR, "Two").frame) - middle(label(facts, PAIR, "One").frame));
  return { platter, inset, width, step, height: platter.height - 2 * inset, first, second };
}

export function tabBar(facts) {
  const { height } = facts.frame(THREE);
  const { platter, inset, width, step } = sizes(facts);
  return {
    source: "tabs",
    open: [
      { what: "The glass material: its blur, its shadow and the light along its edge; one measured fill and edge color are drawn" },
      unmeasured("The width of an item when all do not fit at their own"),
    ],
    root: {
      name: "bar",
      source: "measured",
      style: { width: "fill", height, justifyContent: "center", alignItems: "start", paddingTop: platter.y },
      parts: [
        {
          name: "platter",
          style: { height: platter.height, padding: inset - 1, borderRadius: platter.height / 2, borderWidth: 1, borderStyle: "solid", borderColor: facts.color("tabEdge", THREE, "edge"), background: facts.color("tabFill", THREE, "fill") },
          parts: [
            {
              name: "item",
              style: { width, direction: "column" },
              when: [{ if: ["!first"], style: { marginStart: round(step - width) } }],
              repeat: "slot:content",
              slot: "item",
            },
          ],
        },
      ],
    },
  };
}

export function tabBarItem(facts) {
  const { platter, inset, height, first } = sizes(facts);
  const [icon] = facts.case(THREE).parts.pictures;
  const marked = facts.case(PAIR).parts.pictures.at(-1);
  const badge = facts.probe(PAIR, "badge");
  const number = label(facts, PAIR, "New");
  const top = facts.probe(PAIR, "badgeTop").y;
  const tall = round(2 * (number.frame.y + number.frame.height / 2 - top));
  const plain = facts.case(THREE).parts.labels.find((one) => one.text === "Two" && one.color.light !== first.color.light);
  const glass = pair(facts, THREE, "fill");
  const color = (token, name, field) => facts.color(token, THREE, name, field, glass);
  const from = (y) => round(y - platter.y - inset);
  return {
    source: "tabs",
    open: [{ if: ["!slot:icon"], what: "An item without a picture, which the UIKit host has not measured" }],
    root: {
      name: "item",
      source: "measured",
      style: { direction: "column", alignItems: "center", width: "fill", height, borderRadius: height / 2, color: color("tabItem", "ink.Two", "color") },
      when: [
        { if: ["selected"], style: { background: facts.color("tabSelected", THREE, "selected", "color"), color: ink(facts, "tabChosen", first, { own: true, author: "accentColor" }) } },
        { if: ["disabled"], style: { color: color("tabDisabled", "icon.281", "color") } },
      ],
      parts: [
        { name: "icon", style: { position: "absolute", top: from(icon.y), left: 0, right: 0, justifyContent: "center" }, slot: "icon" },
        {
          name: "label",
          style: { position: "absolute", top: from(first.frame.y), left: 0, right: 0, justifyContent: "center", whiteSpace: "nowrap", ...font(plain), lineHeight: plain.frame.height },
          when: [{ if: ["selected"], style: font(first) }],
          slot: "label",
        },
        {
          name: "badge",
          only: ["slot:badge"],
          // The badge starts at a place of the picture, which stands in the middle.
          style: { position: "absolute", top: from(top), left: { percent: 50, plus: round(badge.x - middle(marked)) }, height: tall, minWidth: tall, paddingX: round(number.frame.x - badge.x), borderRadius: tall / 2, alignItems: "center", justifyContent: "center", whiteSpace: "nowrap", ...font(number), color: "#ffffff", background: facts.color("tabBadge", PAIR, "badge", "color") },
          slot: "badge",
        },
        { name: "content", slot: "content" },
      ],
    },
  };
}
