// The bar of tabs of an iPad, which stands over the top of the page: a capsule of glass with the
// button of the sidebar and the title of each tab, and the picture of a tab that is pinned to its end.
// The places and the colors come from the pictures of an iPad (ios-panels-host/Columns.swift).
import { round } from "../../../target/look-tools/look-facts.cjs";
import { apart, font, label, placed, unmeasured } from "./shared.mjs";
import { sidebarMark } from "./split.mjs";

/// The number of a bar that stands at the top, and the one of a bar that can open a sidebar.
const [TOP, BUTTON] = ["top-tabs", "sidebar-button"];
const IS_TOP = `has:${TOP}`;
const PINNED = "variant:pinned";
const [BAR, SHORT] = ["tabs-top", "tabs-top-sidebar"];
const SHADOW = "0px 8px 32px 0px #00000017";

/// The capsule, how far its tabs stand inside it, and the button of the sidebar and a pinned tab, as
/// wide as the pictures show them: the bar stands in the middle, so its sides say how wide it is.
const [HEIGHT, INSET] = [44, 5];
const [BUTTON_WIDTH, PINNED_WIDTH] = [55, 50];
const TAB = HEIGHT - 2 * INSET;
/// The start of the capsule and of its chosen tab, in the picture without the second tab.
const [START, CHOSEN] = [413, 473];

/// The bar of an iPad.
function capsule(facts) {
  const light = [0, 1].map((at) => `inset 0px 0px 0px ${(at + 1) / 2}px ${apart(facts, `topTabsRim${at}`, BAR, `rim.${at}`)}`).join(", ");
  const mark = facts.probe(SHORT, "toggle");
  const corner = { x: START + INSET, y: INSET };
  return {
    name: "top-tabs",
    only: [IS_TOP],
    style: { height: HEIGHT, justifyContent: "center" },
    parts: [
      {
        name: "capsule",
        style: { height: HEIGHT, padding: INSET, borderRadius: HEIGHT / 2, background: apart(facts, "topTabsFill", BAR, "fill"), boxShadow: `${light}, ${SHADOW}` },
        parts: [
          { name: "sidebar-button", only: [`has:${BUTTON}`], style: { position: "relative", width: BUTTON_WIDTH, height: TAB, color: apart(facts, "topTabsButton", SHORT, "toggle", "color") }, parts: [placed(facts, "tabs-sidebar", mark, sidebarMark(mark, "tabs"), corner)] },
          { name: "tab", repeat: "slot:content", slot: "item" },
        ],
      },
    ],
  };
}

/// What a tab has in the bar of an iPad in place of its picture over its label.
function tabInTop(facts, item) {
  const [chosen, plain] = ["One", "Three"].map((title) => label(facts, SHORT, title));
  const { x, height: lineHeight } = chosen.frame;
  const words = {
    name: "title",
    only: [IS_TOP, `!${PINNED}`],
    style: { whiteSpace: "nowrap", ...font(plain), lineHeight },
    when: [{ if: ["selected"], style: { ...font(chosen), lineHeight } }],
    slot: "label",
  };
  const picture = { name: "picture", only: [IS_TOP, PINNED], slot: "icon" };
  return {
    ...item.root,
    when: [
      ...item.root.when,
      { if: [IS_TOP], style: { direction: "row", width: "auto", height: TAB, borderRadius: TAB / 2, paddingX: round(x - CHOSEN) } },
      { if: [IS_TOP, PINNED], style: { width: PINNED_WIDTH, paddingX: 0, justifyContent: "center" } },
    ],
    parts: [words, picture, ...item.root.parts.map((part) => ({ ...part, only: [...(part.only ?? []), `!${IS_TOP}`] }))],
  };
}

/// The bar of tabs and its item, with the bar that an iPad has at the top.
export function withTopTabs(facts, bar, item) {
  const below = bar.root.parts.map((part) => ({ ...part, only: [...(part.only ?? []), `!${IS_TOP}`] }));
  return {
    "tab-bar": {
      ...bar,
      hands: [...(bar.hands ?? []), `number:${TOP}`],
      open: [...bar.open, unmeasured("The bar at the top of an iPad when its tabs do not fit", IS_TOP)],
      root: { ...bar.root, parts: [...below, capsule(facts)] },
    },
    "tab-bar-item": { ...item, root: tabInTop(facts, item) },
  };
}
