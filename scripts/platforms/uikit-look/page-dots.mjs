// The row of dots that says which of several pages is shown, and the capsule behind it.
import { round } from "../look-facts.mjs";
import { film } from "./shared.mjs";

const PLAIN = "page-indicator";
const PROMINENT = "page-indicator.prominent";

/// How far the dots lie apart, how long the one that fills up is, and the space around them.
function measures(facts) {
  const { width, height } = facts.frame(PLAIN);
  const [first, second, third] = [0, 1, 2].map((place) => facts.probe(PLAIN, `dot.${place}`));
  const [long, after] = [0, 1].map((place) => facts.probe("page-indicator.progress", `dot.${place}`));
  const size = long.height;
  const pitch = round(second.x - first.x);
  if (facts.case(PLAIN).given.background !== "#000000" || third.x - second.x !== pitch) throw new Error("the page dots are not measured on black at one distance");
  const share = first.color.slice(1, 3);
  facts.add("pageDot", { light: `#ffffff${share}`, dark: `#ffffff${share}`, source: "measured" });
  facts.add("pageDotCurrent", { light: second.color, dark: second.color, source: "measured" });
  return { height, size, pitch, wide: round(after.x - long.x - pitch + size), around: round((width - 3 * pitch) / 2) };
}

/// A picture in place of a dot, in the color of the dot, and the space above and below it.
function pictures(facts) {
  const [first, second] = facts.case("page-indicator.pictures").parts.pictures;
  return { gap: round((second.x - first.x - first.width) / 2), above: first.y };
}

/// The colors on the capsule: UIKit draws the pages behind the shown one lighter than those ahead.
function onCapsule(facts) {
  const grounds = [PROMINENT, "page-indicator.prominent.on-white"];
  const capsule = (id) => ["light", "dark"].map((scheme) => facts.case(id).scenes[scheme].measured.behind);
  const color = (token, name, under) => film(facts, token, grounds.map((id) => ({ id, name, under: under?.(id) })));
  return { capsule: color("pageCapsule", "behind"), passed: color("pageDotPassed", "dot.0", capsule), ahead: color("pageDotAhead", "dot.2", capsule) };
}

const CURRENT = { background: "$pageDotCurrent" };

export function pageIndicator(facts) {
  const { height, size, pitch, wide, around } = measures(facts);
  const { gap, above } = pictures(facts);
  const { capsule, passed, ahead } = onCapsule(facts);
  const dot = {
    name: "dot",
    only: ["!slot:content"],
    repeat: "count",
    style: { width: size, height: size, marginX: round((pitch - size) / 2), borderRadius: size / 2, background: "$pageDot" },
    when: [
      { if: ["variant:prominent", "before:index"], style: { background: passed } },
      { if: ["variant:prominent", "after:index"], style: { background: ahead } },
      { if: ["current", "!has:progress"], style: CURRENT },
      { if: ["current", "has:progress"], style: { width: wide } },
    ],
    parts: [
      { name: "progress", only: ["current", "has:progress"], style: { height: size, borderRadius: size / 2, width: { times: "progress", dp: round(wide - size), plus: size }, ...CURRENT } },
    ],
  };
  const picture = {
    name: "picture",
    only: ["slot:content"],
    repeat: "slot:content",
    style: { marginX: gap, color: "$pageDot" },
    when: [
      { if: ["variant:prominent", "before:index"], style: { color: passed } },
      { if: ["variant:prominent", "after:index"], style: { color: ahead } },
      { if: ["current"], style: { color: "$pageDotCurrent" } },
    ],
    slot: "item",
  };
  // A part of its own: the background that an app gives the control lies under the capsule.
  const under = { name: "capsule", only: ["variant:prominent"], style: { position: "absolute", left: 0, top: 0, right: 0, bottom: 0, background: capsule, borderRadius: height / 2 } };
  return {
    source: "pageControl",
    defaults: { index: 0 },
    open: [{ if: ["!has:count", "!slot:content"], what: "The number of pages is not known" }],
    root: {
      name: "dots",
      source: "measured",
      style: { position: "relative", alignItems: "center", justifyContent: "center", height, paddingX: around },
      when: [{ if: ["slot:content"], style: { height: "auto", paddingY: above } }],
      parts: [under, dot, picture],
    },
  };
}
