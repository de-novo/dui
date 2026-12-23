// Tab views: a page in a box, with the segments that choose it over one side of the box.
import { round, sized } from "./facts.mjs";
import { corner, glassShadow, rings } from "./splits.mjs";
import { besideSidebar } from "./tab-sidebar.mjs";
import { segment, segmentedControl, segmentHeight } from "./segments.mjs";

const SIDES = ["left", "right"];
const SIDEWAYS = `variant:${SIDES.join("|")}`;
const caseOf = (variant, size) => [variant ? `page.${variant}` : "page", size].filter((one) => one && one !== "regular").join("-");

const WINDOW = ["variant:window"];
const tabsOf = (part) => ["tab-bar.window", part].filter(Boolean).join("-");

/// The track with the tabs of a window: the front tab on glass, a line between two others.
function windowTrack(facts) {
  const { height } = facts.frame(tabsOf());
  const shape = facts.probe(tabsOf("last"), "shape");
  const pill = facts.probe(tabsOf(), "pill");
  const line = facts.probe(tabsOf("three"), "between");
  const [side, inset] = [shape.x, pill.y - 1];
  return {
    room: { width: "fill", height, paddingX: side, background: "#00000000", borderRadius: 0 },
    track: {
      name: "track",
      source: "measured",
      only: WINDOW,
      style: { grow: 1, padding: inset, gap: 1, overflow: "hidden", borderRadius: height / 2, background: facts.color("windowTabTrack", tabsOf(), "track") },
      parts: [
        {
          name: "place",
          repeat: "slot:content",
          style: { position: "relative", grow: 1, flexBasis: 0, minWidth: 0 },
          parts: [
            {
              name: "line",
              source: "measured",
              only: ["!first"],
              style: { position: "absolute", left: -1, top: line.y - inset, width: line.width, height: line.height, background: facts.color("windowTabLine", tabsOf("three"), "between", "color") },
              when: ["item", "previous"].map((one) => ({ if: [`${one}:selected`], style: { background: "#00000000" } })),
            },
            { name: "tab", style: { grow: 1, direction: "column", minWidth: 0 }, slot: "item", stretch: true },
          ],
        },
      ],
    },
  };
}

/// The tab of a window: its title in the middle, and at its end the view that an app adds.
function windowTab(facts) {
  const ink = (token, probe) => facts.color(token, tabsOf(), probe, "color");
  const color = (token, probe, field) => facts.color(token, tabsOf(), probe, field);
  const { height, y } = facts.probe(tabsOf(), "pill");
  const { x, width } = facts.probe(tabsOf("accessory"), "accessory");
  const end = facts.frame(tabsOf()).width - facts.probe(tabsOf("last"), "shape").x - (y - 1);
  return {
    when: [
      { if: WINDOW, style: { height: height + 2, borderRadius: height / 2 + 1, fontSize: 11, position: "relative", minWidth: 0, color: ink("windowTabInk", "ink") } },
      { if: [...WINDOW, "slot:label"], style: { paddingX: 0, paddingBottom: 1 } },
      { if: [...WINDOW, "selected"], style: { background: color("windowTabFill", "pill", "color"), color: ink("windowTabChosenInk", "chosenInk"), boxShadow: `${rings(color("windowTabRim", "pillRim"), color("windowTabRimInner", "pillRimInner"))}, ${glassShadow(facts)}` } },
      { if: [...WINDOW, "selected", "inactive"], style: { boxShadow: rings("$windowTabRimInactive", "$windowTabRimInnerInactive") } },
    ],
    accessory: { name: "accessory", source: "measured", only: ["slot:accessory"], style: { position: "absolute", top: 0, bottom: 0, right: round(end - x - width), alignItems: "center" }, slot: "accessory" },
  };
}

/// The segments of a tab view. Those at a side are turned, from the top down on both sides.
export function tabBar(facts) {
  const base = segmentedControl(facts);
  const [place] = base.root.parts;
  const left = { if: ["variant:left"], style: { direction: "row-reverse" } };
  const { room, track } = windowTrack(facts);
  return {
    ...base,
    source: "tabView",
    hands: [...base.hands, "variant"],
    plain: [...base.plain, "bottom"],
    root: {
      ...base.root,
      when: [...base.root.when, left, { if: [SIDEWAYS], style: { background: seeThrough(facts) } }, { if: WINDOW, style: room }],
      // The first repetition takes the tabs, so the one that stands behind a condition goes first.
      parts: [track, { ...place, when: [...(place.when ?? []), left] }],
    },
  };
}

/// At a side the track lies over the box, which shows through: black in a light window and
/// white in a dark one, as strong as the track beside the box shows it.
function seeThrough(facts) {
  const channel = (color) => parseInt(color.slice(1, 3), 16);
  const track = (scheme) => channel(facts.probe("page.left", "track", scheme).color);
  // The page with a line around it shows the window under it.
  const under = (scheme) => channel(facts.probe("page.line", "fill", scheme));
  const alpha = { light: 1 - track("light") / under("light"), dark: (track("dark") - under("dark")) / (255 - under("dark")) };
  const written = (share) => Math.round(share * 255).toString(16).padStart(2, "0");
  facts.add("sideTabTrack", { light: `#000000${written(alpha.light)}`, dark: `#ffffff${written(alpha.dark)}`, source: "measured" });
  return "$sideTabTrack";
}

/// A tab has more room beside its title than a segment has, which the width of all three shows.
export function tabItem(facts) {
  const base = segment(facts);
  const more = (size) => {
    const track = facts.frame(caseOf(null, size)).width - 2 * facts.probe(caseOf(null, size), "trackStart").x;
    return (track - facts.case(`segmented-control-${size}`).geometry.intrinsicContentSize.width) / 6;
  };
  const when = base.root.when.map((entry) => {
    const { paddingX } = entry.style;
    const size = entry.if.find((one) => one.startsWith("size:"))?.slice(5) ?? "regular";
    if (paddingX === undefined || size === "extra-large") return entry;
    return { ...entry, style: { paddingX: round(paddingX + more(size)) } };
  });
  const window = windowTab(facts);
  return {
    ...base,
    source: "tabView",
    plain: [...base.plain, "bottom", ...SIDES],
    root: { ...base.root, when: [...when, ...window.when], parts: [...base.root.parts, window.accessory] },
  };
}

/// The rect of the box, by the flat area inside its rim of half a point, and of the page.
function measures(facts, variant, size) {
  const id = caseOf(variant, size);
  const { width, height } = facts.frame(id);
  const area = facts.probe(id, "area");
  const { page } = facts.case(id).parts;
  const box = { top: Math.floor(area.y), left: Math.floor(area.x), bottom: Math.round(height - area.y - area.height - 0.4), right: Math.round(width - area.x - area.width - 0.4) };
  return { box, page: { top: page.y, left: page.x, bottom: height - page.y - page.height, right: width - page.x - page.width } };
}

/// Room around the box, and inside it around the page.
function boxStyle(facts, variant, size) {
  const { box, page } = measures(facts, variant, size);
  const names = { top: "Top", left: "Start", bottom: "Bottom", right: "End" };
  const style = {};
  for (const [side, name] of Object.entries(names)) {
    style[`margin${name}`] = box[side];
    style[`padding${name}`] = round(page[side] - box[side]);
  }
  return style;
}

/// Where the segments stand: their middle lies a point outside the edge of the box.
function tabsStyle(facts) {
  const top = (size) => {
    const track = facts.probe(caseOf(null, size), "track");
    return { top: Math.round(track.y + track.height / 2 - segmentHeight(facts, size) / 2) };
  };
  const { regular, entries } = { regular: top("regular"), entries: ["mini", "small", "large"].map((size) => ({ if: [`size:${size}`], style: top(size) })) };
  const bottom = facts.probe("page.bottom", "track");
  const middle = bottom.y + bottom.height / 2;
  const below = Math.round(facts.frame("page.bottom").height - middle - segmentHeight(facts, "regular") / 2);
  const turned = (side, degrees) => {
    const track = facts.probe(`page.${side}`, "track");
    const from = Math.round(track.x + track.width / 2 - segmentHeight(facts, "regular") / 2);
    const width = segmentHeight(facts, "regular");
    // The segments stand in the middle of the view's frame, which reaches further down than its box.
    const length = facts.frame("page").width - 2 * facts.probe("page", "trackStart").x;
    const top = Math.round(2 * track.y + length - facts.frame(`page.${side}`).height);
    return { if: [`variant:${side}`], style: { top, bottom: 0, width, ...(side === "left" ? { left: from, right: "auto" } : { left: "auto", right: facts.frame("page.right").width - from - width }) }, degrees };
  };
  const [left, right] = [turned("left", -90), turned("right", 90)];
  return {
    name: "tabs",
    source: "measured",
    only: ["slot:tab-bar"],
    style: { position: "absolute", left: 0, right: 0, justifyContent: "center", alignItems: "center", ...regular },
    when: [...entries, { if: ["variant:bottom"], style: { top: "auto", bottom: below } }, ...[left, right].map(({ degrees, ...one }) => one)],
    parts: [
      {
        name: "bar",
        style: { shrink: 0 },
        when: [left, right].map(({ if: conditions, degrees }) => ({ if: conditions, style: { transform: { rotate: degrees } } })),
        slot: "tab-bar",
      },
    ],
  };
}

export function page(facts) {
  const color = (token, probe, id = "page") => facts.color(token, id, probe);
  const line = color("tabLine", "rim", "page.line");
  const sizes = ["mini", "small", "large"].map((size) => ({ if: [`size:${size}`], style: boxStyle(facts, null, size) }));
  const variants = ["bottom", "left", "right", "bezel", "line"].map((variant) => ({ if: [`variant:${variant}`], style: boxStyle(facts, variant) }));
  const boxed = "variant:bezel|line";
  const box = {
    name: "box",
    source: "measured",
    style: {
      direction: "column", grow: 1, background: color("tabBox", "fill"), borderRadius: corner(facts, "page", "box", 2, "light"),
      boxShadow: rings(color("tabRim", "rim"), color("tabRimInner", "rimInner")), ...boxStyle(facts),
    },
    when: [
      ...sizes,
      ...variants,
      { if: ["variant:bottom", "size:small"], style: boxStyle(facts, "bottom", "small") },
      { if: ["variant:line"], style: { background: "#00000000", borderRadius: 0, boxShadow: "none", border: 1, borderColor: line, padding: 0, margin: 0 } },
    ],
    slot: "content",
  };
  return {
    source: "tabView",
    open: [{ if: ["size:mini|large", "variant:bottom|left|right"], what: "The room around the box in this size, which was measured with the tabs at the top" }],
    root: {
      name: "page",
      style: { position: "relative", direction: "column", width: "fill", height: "fill", color: "$label" },
      parts: [
        { ...box, only: ["slot:tab-bar", `!${boxed}`] },
        { ...box, only: [boxed] },
        { name: "content", only: ["!slot:tab-bar", `!${boxed}`], style: { direction: "column", grow: 1 }, when: [{ if: ["slot:sidebar"], style: { marginStart: besideSidebar(facts) } }], slot: "content" },
        tabsStyle(facts),
        { name: "sidebar", only: ["slot:sidebar"], style: { position: "absolute", left: 0, top: 0, bottom: 0, zIndex: 1 }, slot: "sidebar" },
      ],
    },
  };
}
