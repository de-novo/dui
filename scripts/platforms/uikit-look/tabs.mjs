// The tab bar of iOS 26: a glass capsule in the middle of the bar, with a capsule behind the
// chosen item. The places of the platter, the pictures and the texts are UIKit's answers; the
// colors and the chosen item's capsule come from the host's pictures.
import { round, uikitFont as font, uikitGlass as glassEdge, uikitInk as ink, uikitLabel as label, uikitPair as pair, uikitOpen as unmeasured } from "../../../target/look-tools/look-facts.cjs";

const [THREE, PAIR] = ["tab-bar", "tab-bar.pair"];
const [ABOVE, APART] = ["tab-bar.accessory", "tab-bar.search"];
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

/// The accessory above the bar: a capsule of glass as wide as the bar, which the application's
/// view fills. UIKit stretches that view, so its label says where the capsule is.
function accessory(facts) {
  const { frame } = label(facts, ABOVE, "Playing");
  const bar = round(facts.case(ABOVE).parts.pictures[0].y - facts.case(PAIR).parts.pictures[0].y);
  return {
    name: "accessory",
    only: ["slot:accessory"],
    style: { height: frame.height, marginBottom: round(bar - frame.y - frame.height), marginStart: frame.x, marginEnd: frame.x, alignItems: "center", borderRadius: frame.height / 2, ...glassEdge(facts, "tabAccessoryLight", pair(facts, ABOVE, "accessoryEdge"), pair(facts, ABOVE, "accessory")), background: facts.color("tabAccessoryFill", ABOVE, "accessory"), color: facts.color("tabAccessoryText", ABOVE, "ink.Playing", "color") },
    slot: "accessory",
  };
}

export function tabBar(facts) {
  const { height } = facts.frame(THREE);
  const glass = { ...glassEdge(facts, "tabLight", pair(facts, THREE, "edge"), pair(facts, THREE, "fill")), background: facts.color("tabFill", THREE, "fill") };
  const { platter, inset, width, step } = sizes(facts);
  // The search tab stands in the middle of a circle as high as the capsule of the others.
  const search = facts.case(APART).parts.pictures.at(-1);
  const apart = round(facts.frame(APART).width - middle(search) - platter.height / 2);
  return {
    source: "tabs",
    open: [
      { what: "The glass material: its blur; one measured fill is drawn, with the light along its edge" },
      unmeasured("The width of an item when all do not fit at their own"),
    ],
    root: {
      name: "bar",
      source: "measured",
      style: { width: "fill", direction: "column" },
      parts: [
        accessory(facts),
        {
          name: "tabs",
          style: { height, justifyContent: "center", alignItems: "start", paddingTop: platter.y },
          when: [{ if: ["slot:search"], style: { paddingX: apart } }],
          parts: [
        {
          name: "platter",
          style: { height: platter.height, padding: inset, borderRadius: platter.height / 2, ...glass },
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
        { name: "between", only: ["slot:search"], style: { grow: 1 } },
        { name: "search", only: ["slot:search"], style: { width: platter.height, height: platter.height, padding: inset, borderRadius: platter.height / 2, ...glass }, slot: "search" },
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
        { name: "icon", style: { position: "absolute", top: from(icon.y), left: 0, right: 0, justifyContent: "center" }, when: [{ if: ["variant:search"], style: { top: from(facts.case(APART).parts.pictures.at(-1).y) } }], slot: "icon" },
        {
          name: "label",
          only: ["!variant:search"],
          style: { position: "absolute", top: from(first.frame.y), left: 0, right: 0, justifyContent: "center", whiteSpace: "nowrap", ...font(plain), lineHeight: plain.frame.height },
          when: [{ if: ["selected"], style: { ...font(first), lineHeight: first.frame.height } }],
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
