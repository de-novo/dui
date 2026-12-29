// The lists of SwiftUI: the list, its sections and their rows. What stands behind the rows and
// the lines between them belong to the list and the section, because a chosen row joins the
// next one and hides the lines beside it; a row places and colors its content.
import { row } from "./containers.mjs";
import { round } from "../../../target/look-tools/look-facts.cjs";
import { ICONS_HANDED, background, badge, bands, sizedRows, wordsOverBackground, wordsStart } from "./list-rows.mjs";
import { CARDS_HANDED, IN_CARD, cardRow, cardSection, inCardRow } from "./swiftui-forms.mjs";
import { bandCorner } from "./tables.mjs";

/// SwiftUI's own styles; a list that names none is inset.
const STYLES = { inset: "list", plain: "list.plain", sidebar: "list.sidebar", bordered: "list.bordered" };
const HANDS = ["variant:inset", "size", "focused", "inactive"];
const SIDEBAR = ["variant:sidebar"];
const ROUND = ["!variant:plain|bordered"];

const labels = (facts, id) => facts.case(id).parts.labels.map((one) => one.frame);
/// The host gives the place of a text 4 points inside its row, and 2 at the bottom.
const rowAt = ({ y, height }) => ({ y: y - 4, height: height + 6 });
const width = (facts, id) => facts.frame(id).width;

/// A style for each variant, the first of them without a condition.
function byStyle(of) {
  const [[, first], ...others] = Object.entries(STYLES).map(([variant, id]) => [variant, of(id, variant)]);
  const other = others.map(([variant, style]) => ({ if: [`variant:${variant}`], style }));
  return { style: first, when: other.filter(({ style }) => JSON.stringify(style) !== JSON.stringify(first)) };
}

/// The places of the rows, headers and footers of one style.
function places(facts, id) {
  const { width: border } = edge(facts, id);
  const rows = labels(facts, id).map(rowAt);
  const headers = labels(facts, `${id}-headers`).map(rowAt);
  const [, , end, next] = headers;
  return {
    border,
    above: rows[0].y - border,
    row: rows[0].height,
    header: next.height,
    gap: next.y - end.y - end.height,
    afterFirst: headers[1].y - headers[0].y - headers[0].height,
  };
}

/// The border of a bordered list, inside which its content stands.
function edge(facts, id) {
  return { width: id === STYLES.bordered ? facts.probe(id, "border").height : 0 };
}

/// The room beside the lines, inside the border.
function lineSides(facts, id, probe) {
  const line = facts.probe(probe === "headerLine" ? `${id}-headers` : id, probe);
  const { width: border } = edge(facts, id);
  return { left: line.x - border, right: round(width(facts, id) - line.x - line.width - border) };
}

const behindAll = { position: "absolute", left: 0, right: 0, top: 0, bottom: 0 };

/// Under a label the line begins at the words.
function underWords(facts) {
  const { style, when } = byStyle((id) => (id === STYLES.sidebar ? {} : { left: lineSides(facts, id, "line").left + wordsStart(facts) }));
  return { style, when: when.filter((one) => !one.if.includes(SIDEBAR[0])) };
}

/// The chosen rows, which join, with the line between two of them.
function chosen(facts) {
  const corner = bandCorner(facts);
  const inset = facts.probe("list-one", "chosen").x;
  const corners = { borderTopLeftRadius: corner, borderTopRightRadius: corner, borderBottomLeftRadius: corner, borderBottomRightRadius: corner };
  const joint = (token, id) => facts.color(token, id, "joint", "color");
  const flat = ["variant:plain|bordered"];
  const sides = byStyle((id) => (id === STYLES.sidebar ? {} : lineSides(facts, id, "line")));
  const { style: besideIcon, when: besideIcons } = underWords(facts);
  return [
    {
      name: "chosen",
      source: "measured",
      only: ["item:selected"],
      style: { ...behindAll, background: "$unemphasizedSelectedContent" },
      when: [
        { if: ["focused"], style: { background: "$selectedContent" } },
        { if: ROUND, style: { left: inset, right: inset, ...corners } },
        { if: [...ROUND, "previous:selected"], style: { borderTopLeftRadius: 0, borderTopRightRadius: 0 } },
        { if: [...ROUND, "next:selected"], style: { borderBottomLeftRadius: 0, borderBottomRightRadius: 0 } },
      ],
    },
    {
      name: "joint",
      source: "measured",
      only: ["item:selected", "next:selected", "!variant:sidebar"],
      style: { position: "absolute", bottom: 0, height: 1, ...sides.style, background: joint("listJoint", "list-chosen") },
      when: [
        ...sides.when.filter((one) => !one.if.includes(SIDEBAR[0])),
        { if: ["item:has:labelled"], style: besideIcon },
        ...besideIcons.map((one) => ({ ...one, if: ["item:has:labelled", ...one.if] })),
        { if: ["focused"], style: { background: joint("listJointFocused", "list-chosen-focused") } },
        { if: flat, style: { background: joint("flatListJoint", "list.plain-chosen") } },
        { if: [...flat, "focused"], style: { background: joint("flatListJointFocused", "list.plain-chosen-focused") } },
      ],
    },
  ];
}

/// The line under a row, a header or a footer.
function line(facts, name, probe, only, when = []) {
  const sides = byStyle((id) => (id === STYLES.sidebar ? {} : lineSides(facts, id, probe)));
  return {
    name,
    source: "measured",
    only: ["!variant:sidebar", ...only],
    style: { position: "absolute", bottom: 0, height: 1, ...sides.style, background: "$listLine" },
    when: [...sides.when.filter((one) => !one.if.includes(SIDEBAR[0])), ...when],
  };
}

/// The line under a row, which the app can move or take away, and a chosen row beside it hides.
function rowLine(facts, name, only) {
  const from = byStyle((id) => (id === STYLES.sidebar ? {} : { left: { times: "item:line-start", dp: 1, plus: lineSides(facts, id, "line").left } }));
  const to = byStyle((id) => (id === STYLES.sidebar ? {} : { right: "auto", width: { times: "item:line-end", dp: 1 } }));
  const moved = (number, { style, when }) => [{ if: [`item:has:${number}`], style }, ...when.filter((one) => !one.if.includes(SIDEBAR[0])).map((one) => ({ if: [`item:has:${number}`, ...one.if], style: one.style }))];
  const beside = ["!item:selected", "!next:selected", "!item:has:no-line-below", "!next:has:no-line-above", "!has:striped"];
  return line(facts, name, "line", [...only, ...beside], [...moved("labelled", underWords(facts)), ...moved("line-start", from), ...moved("line-end", to)]);
}

/// The header of the first section floats at the top edge, over a darker line of two halves.
function floating(facts) {
  const half = (name, probe, token, bottom, sides) => ({
    name,
    source: "measured",
    only: ["has:first", "!variant:sidebar"],
    style: { position: "absolute", bottom, height: 0.5, ...sides.style, background: facts.color(token, "list-sections", probe) },
    when: sides.when.filter((one) => !one.if.includes(SIDEBAR[0])),
  });
  const all = { style: { left: 0, right: 0 }, when: [] };
  const inner = byStyle((id) => (id === STYLES.sidebar ? {} : lineSides(facts, id, "headerLine")));
  return [
    half("edge", "firstLineEdge", "floatingEdge", 0.5, all),
    half("edge-below", "firstLineEdgeBelow", "floatingEdgeBelow", 0, all),
    half("over", "firstLine", "floatingLine", 0.5, inner),
    half("over-below", "firstLineBelow", "floatingLineBelow", 0, inner),
  ];
}

export function list(facts) {
  facts.color("listLine", "list", "line", "color");
  const top = byStyle((id) => ({ marginTop: places(facts, id).above }));
  const gap = byStyle((id) => ({ marginTop: places(facts, id).gap }));
  const sections = "item:list-section";
  const { border } = places(facts, STYLES.bordered);
  const { band, rest } = bands(facts, facts.probe("list-one", "chosen").x, places(facts, STYLES.inset).row);
  const only = (conditions, { style, when }) => [{ if: conditions, style }, ...when.map((one) => ({ if: [...conditions, ...one.if], style: one.style }))];
  return {
    source: "list",
    hands: [...HANDS, "first", "last"],
    plain: ["inset"],
    root: {
      name: "list",
      style: { direction: "column", width: "fill", background: "$textBackground", color: "$label", overflow: "hidden" },
      when: [
        { if: SIDEBAR, style: { background: "$sidebar" } },
        { if: ["variant:bordered"], style: { padding: border } },
      ],
      parts: [
        { name: "border", source: "measured", only: ["variant:bordered"], style: { ...behindAll, border, borderColor: facts.color("listBorder", STYLES.bordered, "border", "color") } },
        {
          name: "place",
          source: "measured",
          repeat: "slot:content",
          style: { position: "relative", direction: "column", width: "fill" },
          when: [...only(["first", `!${sections}`], top), ...only(["!first", sections], gap), ...only(["previous:list-section", `!${sections}`], gap)],
          parts: [
            band,
            ...chosen(facts),
            rowLine(facts, "line", [`!${sections}`, "!last"]),
            { name: "item", style: { position: "relative", direction: "column" }, slot: "item" },
          ],
        },
        rest,
      ],
    },
  };
}

/// A header or a footer: small semibold text.
function heading(facts, name, slot, inSidebar, parts) {
  const side = byStyle((id) => {
    const style = Object.keys(STYLES).find((one) => STYLES[one] === id);
    const { x } = facts.probe(`${id}-headers`, "header");
    // The ink of the "M" begins a point after the place of the text.
    return { height: places(facts, id).header, paddingStart: x - 1 - edge(facts, id).width, paddingEnd: style === "sidebar" ? 2 : rowEnd(facts, id) };
  });
  const sidebar = facts.color("sidebarListHeader", "list.sidebar-headers", "header", "color");
  return {
    name,
    source: "measured",
    only: [`slot:${slot}`],
    style: { position: "relative", alignItems: "center", whiteSpace: "nowrap", fontSize: 11, fontWeight: 600, color: facts.color("listHeader", "list-headers", "header", "color"), ...side.style },
    when: [...side.when, { if: SIDEBAR, style: { color: sidebar, ...inSidebar } }],
    parts: [{ name: "text", slot }, ...parts],
  };
}

/// A section: its header, its rows and its footer, which a sidebar does not show.
export function listSection(facts) {
  const top = byStyle((id) => ({ marginTop: places(facts, id).above }));
  const under = byStyle((id) => ({ marginTop: places(facts, id).afterFirst }));
  const first = (conditions, { style, when }) => [{ if: conditions, style }, ...when.map((one) => ({ if: [...conditions, ...one.if], style: one.style }))];
  return {
    source: "section",
    hands: [...HANDS, CARDS_HANDED],
    plain: ["inset"],
    root: {
      name: "section",
      style: { direction: "column", width: "fill" },
      parts: [
        cardSection(facts),
        ...[
          { name: "above", source: "measured", only: ["has:first", ...SIDEBAR], style: { height: places(facts, STYLES.sidebar).above } },
          heading(facts, "header", "title", {}, [line(facts, "line", "headerLine", ["!has:first"]), ...floating(facts)]),
          {
            name: "rows",
            source: "measured",
            style: { direction: "column" },
            when: [...first(["has:first", "slot:title"], under), ...first(["has:first", "!slot:title", "!variant:sidebar"], top)],
            parts: [
              {
                name: "place",
                repeat: "slot:content",
                style: { position: "relative", direction: "column", width: "fill" },
                parts: [
                  ...chosen(facts),
                  rowLine(facts, "line", ["!last"]),
                  rowLine(facts, "line-end", ["last", "!has:last"]),
                  rowLine(facts, "line-end", ["last", "has:last", "slot:footer"]),
                  { name: "item", style: { position: "relative", direction: "column" }, slot: "item" },
                ],
              },
            ],
          },
          heading(facts, "footer", "footer", { display: "none" }, [line(facts, "line", "headerLine", ["!has:last"])]),
        ].map((part) => ({ ...part, only: [...(part.only ?? []), `!${IN_CARD}`] })),
      ],
    },
  };
}

/// The room after a row's content: an inset list keeps the same on both sides, which gives the
/// room that the last letter leaves.
function rowEnd(facts, id) {
  const room = (one) => {
    const { x, width: ink } = facts.probe(`${one}-ends`, "end");
    return width(facts, one) - x - ink;
  };
  return Math.round(room(id) - room(STYLES.inset)) + lineSides(facts, STYLES.inset, "line").right - edge(facts, id).width;
}

/// A row of a table view, or of a list, which says its style.
export function listRow(facts) {
  const base = row(facts);
  const [selection, content] = base.root.parts;
  const styles = Object.entries(STYLES).map(([variant, id]) => {
    const start = labels(facts, "list")[0];
    const inkStart = facts.probe(id, "rowInk").x - facts.probe("list", "rowInk").x;
    const before = lineSides(facts, STYLES.inset, "line").left + inkStart - edge(facts, id).width;
    const room = { minHeight: places(facts, id).row, paddingStart: before, paddingEnd: rowEnd(facts, id), paddingY: start.y - rowAt(start).y };
    return { if: [`variant:${variant}`], style: room };
  });
  const inList = "variant:inset|plain|sidebar|bordered";
  const when = [
    ...styles,
    ...sizedRows(facts),
    { if: SIDEBAR, style: { color: facts.color("sidebarListInk", "list.sidebar", "rowInk", "color") } },
    ...base.root.when.map((one) => ({ ...one, if: [...one.if, `!${inList}`] })),
    { if: [...SIDEBAR, "selected"], style: { color: facts.color("sidebarListChosenInk", "list.sidebar-one", "chosenInk", "color") } },
    { if: [inList, "selected", "focused"], style: { color: "$onAccent" } },
    { if: ["variant:inset|plain|bordered", "selected", "focused", "inactive"], style: { color: "$label" } },
    { if: [...SIDEBAR, "selected", "focused", "inactive"], style: { color: "$sidebarListChosenInkInactive" } },
  ];
  selection.only.push(`!${inList}`);
  when.push(cardRow(facts));
  const filled = { if: ["slot:badge"], style: { grow: 1, minWidth: 0 } };
  const parts = [background, selection, { ...content, when: [inCardRow, filled, ...wordsOverBackground(facts)] }, badge(facts)];
  return { ...base, hands: [...(base.hands ?? []), CARDS_HANDED, ...ICONS_HANDED], root: { ...base.root, when, parts } };
}
