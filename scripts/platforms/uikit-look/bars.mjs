// The navigation bar and the toolbar of iOS 26: a title and buttons on capsules of glass. The
// places are UIKit's answers for the capsules, pictures and labels; the colors come from the
// host's pictures.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { chevron, sideChevron } from "../shapes.mjs";
import { font, glassEdge, pair, placed, type, unmeasured } from "./shared.mjs";

const NAV = "navigation-bar";
const LARGE = "navigation-bar.large";
const end = ({ x, width }) => x + width;
const parts = (facts, example) => facts.case(example ? `${NAV}.${example}` : NAV).parts;

/// The label with these words and, when a bar has two, with this font size.
function words(facts, example, content, size) {
  const found = parts(facts, example).labels.find((one) => one.text === content && (!size || one.font.pointSize === size));
  if (!found) throw new Error(`${example} has no label ${content}`);
  return found;
}

/// The light along the edge of a capsule of glass.
const light = (facts, token, id, at) => glassEdge(facts, `${token}Light`, pair(facts, id, `edge.${at}`), pair(facts, id, `fill.${at}`));

/// The measured fill of a capsule of glass.
const fill = (facts, token, id, at) => ({ background: facts.color(`${token}Fill`, id, `fill.${at}`) });

const glass = (facts) => ({ ...fill(facts, "bar", NAV, 0), ...light(facts, "bar", NAV, 0) });

/// The bar with a prominent button, and which of its capsules that is.
const DONE = [`${NAV}.prominent`, 2];
const GLASS = { what: "The glass material: its blur; one measured fill is drawn, with the light along its edge" };

/// The room between two capsules, and before the first one.
function room(facts) {
  const [first] = parts(facts).glass;
  const [, second, third] = parts(facts, "group").glass;
  return { side: first.x, between: round(third.x - end(second)), height: first.height };
}

/// The arrow in a disc after a title that opens a menu.
function titleMenu(facts) {
  const id = `${NAV}.menu`;
  const { pictures: [disc] } = parts(facts, "menu");
  const arrow = facts.probe(id, "arrow");
  const title = words(facts, "menu", "Title").frame;
  return {
    name: "menu",
    only: ["has:menu"],
    style: { position: "relative", width: disc.width, height: disc.height, marginStart: round(disc.x - end(title)), borderRadius: disc.height / 2, background: facts.color("barMenu", id, "menu", "color") },
    parts: [{ ...placed(facts, "bar-menu-arrow", arrow, chevron(arrow, "down", "drawn"), disc) }].map((part) => ({ ...part, style: { ...part.style, color: facts.color("barMenuArrow", id, "arrow", "color") } })),
  };
}

/// The number that tells a button it stands in a navigation bar.
export const IN_BAR = "navigation";

/// The words of a button of a navigation bar, which an inactive window dims more than its
/// picture. A toolbar leaves both as they are.
const wordColor = (facts) => facts.color("barWord", NAV, "words.0", "color", pair(facts, NAV, "fill.0"));

/// The words of a button that is disabled, which are fainter than its picture.
const disabledWords = (facts) => facts.color("barWordDisabled", `${NAV}.disabled`, "ink.Off", "color");

/// What stands on a prominent button of a navigation bar. In an active window it is as on one of a
/// toolbar; an inactive window dims it here only.
const prominentWords = (facts) => facts.color("barProminentWord", `${NAV}.prominent`, "icon.1");

/// The image of an application behind a button, on the glass (ios-panels-host/Bars.swift): how far its
/// ends stand from those of the capsule.
const BACK_GROUND = { start: 9, end: 13 };
const BUTTON_GROUND = 13;
const behind = (place) => ({ name: "background", style: { position: "absolute", top: 0, bottom: 0, ...place }, slot: "background" });

/// What stands on glass takes color from it, unless the application gave it one of its own
/// (`navigation-bar-color`, `navigation-bar-image`: a bar button on a blue and on a red bar).
/// In a window that is not the active one the glass is flat, and what stands on it has the dimmed
/// color of the look.
const onGlass = (...only) => ({ if: ["!styled:color", "!disabled", "!inactive", ...only], style: { contentVibrancy: "glass-label", surfaceMaterialSystem: "ios" } });

/// The button that goes back: an arrow on glass and, when it names the page, the name.
export function backButton(facts) {
  const { height } = room(facts);
  const [text, [alone], [wide]] = [words(facts, "back-text", "Home"), parts(facts, "back").glass, parts(facts, "back-text").glass];
  const [arrow, beside] = [facts.probe(`${NAV}.back`, "words.0"), facts.probe(`${NAV}.back-text`, "words.0")];
  const mark = placed(facts, "bar-back", arrow, sideChevron(arrow, "left", "drawn"), alone);
  const { left, ...style } = mark.style;
  const [before, after] = [round(beside.x - wide.x), round(end(wide) - end(text.frame))];
  return {
    source: "navigation",
    open: [GLASS],
    root: {
      name: "capsule",
      source: "measured",
      style: { position: "relative", height, minWidth: height, borderRadius: height / 2, alignItems: "start", shrink: 0, paddingStart: left, ...glass(facts), ...font(text), color: facts.color("barButton", NAV, "words.1", "color", pair(facts, NAV, "fill.1")) },
      when: [
        { if: ["slot:label"], style: { paddingStart: before, paddingEnd: after } },
        // iOS puts the picture of the application in the middle, and one beside a name nearer to it
        // than its own arrow (ios-panels-host/Bars.swift).
        { if: ["slot:icon", "!slot:label"], style: { paddingStart: 0, justifyContent: "center" } },
      ],
      parts: [
        behind({ left: BACK_GROUND.start, right: BACK_GROUND.end, alignItems: "center" }),
        { ...mark, only: ["!slot:icon"], style: { width: style.width, height: style.height, marginTop: style.top }, when: [onGlass()] },
        { name: "icon", style: { alignSelf: "center" }, slot: "icon" },
        { name: "label", style: { whiteSpace: "nowrap", lineHeight: text.frame.height, marginTop: text.frame.y, marginStart: round(text.frame.x - beside.x - arrow.width), color: wordColor(facts) }, when: [onGlass()], slot: "label" },
      ],
    },
  };
}

/// The title and the subtitle under it. They stand in the middle of the bar, or after the
/// buttons at its start.
function titles(facts, name, only, style, after = 0) {
  const [title, small, subtitle] = [words(facts, null, "Title"), words(facts, "subtitle", "Title"), words(facts, "subtitle", "Subtitle")];
  const line = (one) => ({ whiteSpace: "nowrap", lineHeight: one.frame.height });
  return {
    name,
    only: ["!variant:large", "!variant:inline-large", "slot:title|subtitle", ...only],
    style: { direction: "column", marginTop: title.frame.y, ...style },
    when: [{ if: ["slot:subtitle"], style: { marginTop: small.frame.y } }, ...(after ? [{ if: ["slot:leading"], style: { marginStart: after } }] : [])],
    parts: [
      {
        name: "title-line",
        style: { alignItems: "center" },
        parts: [
          { name: "title", style: { ...line(title), ...type(facts, "barTitle", title) }, when: [{ if: ["slot:subtitle"], style: { ...line(small), ...type(facts, "barTitle", small) } }], slot: "title" },
          titleMenu(facts),
        ],
      },
      { name: "subtitle", style: { ...line(subtitle), fontSize: subtitle.font.pointSize, color: type(facts, "barSubtitle", { ...subtitle, font: title.font }).color, marginTop: round(subtitle.frame.y - end({ x: small.frame.y, width: small.frame.height })) }, slot: "subtitle" },
    ],
  };
}

/// A large title in the row of the buttons, at its start. It is darker than the color its label
/// names.
function largeInRow(facts) {
  const title = words(facts, "inline-large", "Title", 34);
  return {
    name: "titles-large",
    only: ["variant:inline-large", "slot:title|subtitle"],
    style: { direction: "column", marginTop: title.frame.y },
    parts: [
      { name: "title", style: { whiteSpace: "nowrap", lineHeight: title.frame.height, ...font(title), color: facts.color("barTitleInRow", `${NAV}.inline-large`, "ink.Title", "color") }, slot: "title" },
      { name: "subtitle", style: { whiteSpace: "nowrap", ...type(facts, "barSubtitle", words(facts, "large.subtitle", "Subtitle")) }, slot: "subtitle" },
    ],
  };
}

/// The title of a page that is not scrolled, on a line of its own under the buttons.
function largeTitle(facts) {
  const alone = words(facts, "large", "Title", 34);
  const [title, subtitle] = [words(facts, "large.subtitle", "Title", 34), words(facts, "large.subtitle", "Subtitle")];
  const bar = facts.frame(NAV).height;
  const bottom = (id, { frame }) => round(facts.frame(id).height - frame.y - frame.height);
  return {
    name: "large",
    only: ["variant:large", "slot:title|subtitle"],
    style: { direction: "column", paddingX: alone.frame.x, paddingTop: round(alone.frame.y - bar), paddingBottom: bottom(LARGE, alone) },
    when: [{ if: ["slot:subtitle"], style: { paddingTop: round(title.frame.y - bar), paddingBottom: bottom(`${LARGE}.subtitle`, subtitle) } }],
    parts: [
      { name: "title", style: { whiteSpace: "nowrap", lineHeight: alone.frame.height, ...type(facts, "barTitle", alone) }, slot: "title" },
      { name: "subtitle", style: { whiteSpace: "nowrap", lineHeight: subtitle.frame.height, ...type(facts, "barSubtitle", subtitle), marginTop: round(subtitle.frame.y - title.frame.y - title.frame.height) }, slot: "subtitle" },
    ],
  };
}

/// The button with three dots, where the bar puts what has no room of its own.
function overflow(facts, name, only) {
  const [frame] = parts(facts, "overflow").glass;
  const dots = facts.probe(`${NAV}.overflow`, "words.0");
  const size = dots.height;
  const step = (dots.width - size) / 2;
  const dot = (at) => ({ name: `dot-${at}`, style: { width: size, height: size, borderRadius: size / 2, marginStart: at ? round(step - size) : 0, background: "$barButton" } });
  return { name, only, style: { width: frame.width, height: frame.height, borderRadius: frame.height / 2, alignItems: "center", justifyContent: "center", ...glass(facts) }, parts: [0, 1, 2].map(dot) };
}

export function navigationBar(facts) {
  const { side, between, height } = room(facts);
  const prompt = words(facts, "prompt", "Prompt");
  const [lead] = parts(facts, "leading").glass;
  const after = round(words(facts, "leading", "Title").frame.x - end(lead));
  const center = { position: "absolute", left: 0, right: 0, top: 0 };
  const color = facts.color("barButton", NAV, "words.1", "color", pair(facts, NAV, "fill.1"));
  const bare = ["slot:title|subtitle|leading|trailing|center|prompt"];
  return {
    source: "navigation",
    plain: ["inline"],
    hands: [`number:${IN_BAR}=1`],
    open: [
      GLASS,
      unmeasured("Where the title goes when the buttons leave it no room in the middle"),
      unmeasured("Where a large title in the row of the buttons stands beside buttons at its start, and the place of its subtitle", "variant:inline-large", "slot:leading|subtitle"),
      { if: ["slot:subtitle", "!variant:large"], what: "The font of the subtitle, which UIKit draws narrower than the system font of its size" },
      { if: ["slot:center", "!has:titleFirst", "!variant:large"], what: "The items for the middle of the bar are behind its button with three dots, as in the navigator style" },
    ],
    root: {
      name: "bar",
      source: "measured",
      style: { width: "fill", direction: "column" },
      parts: [
        { name: "prompt", style: { justifyContent: "center", paddingTop: prompt.frame.y, height: parts(facts, "prompt").glass[0].y, whiteSpace: "nowrap", ...type(facts, "barTitle", prompt), lineHeight: prompt.frame.height }, slot: "prompt" },
        {
          name: "row",
          only: bare,
          style: { position: "relative", width: "fill", color, height: facts.frame(NAV).height, alignItems: "start", paddingX: side },
          parts: [
            titles(facts, "titles", ["!has:titleFirst"], { ...center, alignItems: "center" }),
            { name: "center", only: ["has:titleFirst"], style: { ...center, justifyContent: "center", height }, slot: "center" },
            { name: "center-large", only: ["variant:large"], style: { ...center, justifyContent: "center", alignItems: "center", height }, slot: "center" },
            { name: "leading", style: { gap: between, height }, slot: "leading" },
            titles(facts, "titles-first", ["has:titleFirst"], { alignItems: "start" }, after),
            largeInRow(facts),
            { name: "space", style: { grow: 1 } },
            {
              name: "trailing",
              style: { gap: between, height },
              parts: [
                { name: "items", style: { gap: between, height }, slot: "trailing" },
                overflow(facts, "overflow", ["has:overflow"]),
                overflow(facts, "more", ["!has:overflow", "slot:center", "!has:titleFirst", "!variant:large"]),
              ],
            },
          ],
        },
        largeTitle(facts),
        { name: "content", style: { direction: "column", grow: 1 }, slot: "content" },
      ],
    },
  };
}

/// The bar at the bottom of a page. UIKit gives no frames for its glass: the pictures and texts
/// in it say where it starts.
export function toolbar(facts) {
  const { between, height } = room(facts);
  const [picture] = parts(facts).pictures;
  const [first] = facts.case("toolbar").parts.pictures;
  return {
    source: "navigation",
    root: {
      name: "bar",
      source: "measured",
      style: { width: "fill", height, color: facts.color("toolbarButton", "toolbar", "icon.0"), alignItems: "center", justifyContent: "center", paddingX: round(first.x - (picture.x - parts(facts).glass[1].x)), gap: between },
      parts: [{ name: "content", style: { gap: between, grow: 1, justifyContent: "center" }, slot: "content" }],
    },
  };
}

/// A badge at the corner of a button, as wide as its text needs.
function badge(facts) {
  const id = `${NAV}.badge`;
  const number = words(facts, "badge", "3");
  const capsule = parts(facts, "badge").glass[1];
  const dot = facts.probe(`${NAV}.dot`, "dot.0");
  const pad = round(number.frame.x - facts.probe(id, "badge").x);
  return {
    name: "badge",
    only: ["slot:badge"],
    style: { position: "absolute", top: dot.y, right: round(end(capsule) - end(number.frame) - pad), height: dot.height, minWidth: dot.width, paddingX: pad, borderRadius: dot.height / 2, alignItems: "center", justifyContent: "center", ...type(facts, "barBadgeText", number), color: "#ffffff", lineHeight: number.frame.height, background: facts.color("barBadge", id, "badge", "color") },
    slot: "badge",
  };
}

export function toolbarButton(facts) {
  const { height } = room(facts);
  const text = words(facts, null, "Left");
  const [frame] = parts(facts).glass;
  const [wide] = parts(facts, "prominent").glass;
  const [picture] = parts(facts, "prominent").pictures;
  const [group] = parts(facts, "center").glass;
  const weight = font(text);
  const color = (token, example, probe, at, how) => facts.color(token, `${NAV}${example}`, probe, "color", pair(facts, `${NAV}${example}`, `fill.${at}`), how);
  return {
    source: "navigation",
    open: [
      GLASS,
      { if: ["slot:badge"], what: "UIKit moves a badge by up to a point with the width of its text" },
      { if: ["slot:content"], what: "A view of the application on the glass, which gives it its own size" },
      { if: ["slot:background"], what: "The image behind words that are wider than it, and behind a picture" },
    ],
    root: {
      name: "capsule",
      source: "measured",
      style: { position: "relative", height, minWidth: height, paddingX: round(picture.x - wide.x), borderRadius: height / 2, alignItems: "center", justifyContent: "center", shrink: 0, ...fill(facts, "bar", NAV, 0), fontSize: weight.fontSize, fontWeight: weight.fontWeight },
      when: [
        { if: ["slot:label"], style: { paddingX: round(text.frame.x - frame.x) } },
        { if: ["slot:label", `has:${IN_BAR}`], style: { color: wordColor(facts) } },
        { if: ["disabled"], style: { color: color("barDisabled", ".disabled", "words.0", 0) } },
        { if: ["disabled", "slot:label", `has:${IN_BAR}`], style: { color: disabledWords(facts) } },
        { if: ["variant:prominent"], style: { ...fill(facts, "barProminent", ...DONE), color: facts.color("barProminentText", "toolbar.mixed", "icon.2"), fontWeight: font(words(facts, "prominent", "Done")).fontWeight } },
        { if: ["variant:prominent", `has:${IN_BAR}`], style: { color: prominentWords(facts) } },
        { if: ["variant:shared|bare"], style: { background: "#00000000" } },
        { if: ["variant:bare"], style: { color: facts.color("barBare", `${NAV}.bare`, "icon.0") } },
        { if: ["variant:shared", "slot:label"], style: { paddingX: round(words(facts, "center", "Center").frame.x - group.x) } },
        { if: ["slot:background"], style: { paddingX: BUTTON_GROUND } },
      ],
      parts: [
        // The image keeps its size, and the words stand in its middle.
        { name: "background", slot: "background" },
        { name: "icon", when: [onGlass("!variant:prominent|bare")], slot: "icon" },
        { name: "label", style: { whiteSpace: "nowrap", lineHeight: text.frame.height }, when: [onGlass("!variant:prominent|bare"), { if: ["slot:background"], style: { position: "absolute", inset: 0, alignItems: "center", justifyContent: "center" } }], slot: "label" },
        { name: "content", slot: "content" },
        // Apart from the capsule, so that it does not shine on the badge.
        {
          name: "light",
          only: ["!variant:shared|bare"],
          style: { inset: 0, borderRadius: height / 2, ...light(facts, "bar", NAV, 0) },
          when: [{ if: ["variant:prominent"], style: light(facts, "barProminent", ...DONE) }],
        },
        badge(facts),
      ],
    },
  };
}

/// What several buttons that share one capsule add to a group of buttons.
export function sharedGlass(facts) {
  const { height } = room(facts);
  const { glass: [group], pictures: [first, second] } = parts(facts, "group");
  const space = round(second.x - end(first) - 2 * (first.x - group.x));
  return { space, surface: { height, borderRadius: height / 2, ...glass(facts) } };
}
