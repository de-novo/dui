// Text fields and labels.
import { round, sized } from "./facts.mjs";
import { plain, selectable, text } from "./shared.mjs";
import { arrows } from "./buttons.mjs";
import { boxParts, DRAWN, markParts } from "./marks.mjs";
import { chevron, cross, magnifier } from "../shapes.mjs";

/// The radius of a circle whose edge, half a point inside its top, lies `inset` points
/// from where the circle's box begins: r − √(r − ¼) = inset.
export function radiusAt(inset) {
  let radius = inset;
  for (let step = 0; step < 50; step++) radius = inset + Math.sqrt(Math.max(0, radius - 0.25));
  return round(radius);
}

const TEXT_COLORS = {
  controlText: "controlTextColor",
  label: "labelColor",
  text: "textColor",
  placeholderText: "placeholderTextColor",
};

/// The token of the system color a field draws its string in, as the field answers it.
function textColor(facts, id, fallback) {
  const measured = facts.text(id);
  const name = measured?.color;
  if (!name) return fallback;
  const token = Object.entries(TEXT_COLORS).find(([, one]) => one === name)?.[0];
  if (!token) throw new Error(`${id} draws its text in ${name}, which the table does not name`);
  return `$${token}`;
}

/// A field without the usual bezel: with a line inside its frame, or with nothing around its words.
/// The line of text, a whole number of points high, stands where its base line was measured.
function plainer(facts, kind, name, style) {
  const variant = `variant:${name}`;
  const { regular, entries } = sized((size) => {
    const id = `${kind}.${name}-${size}`;
    const { font, titleRect } = facts.cell(id);
    const { height, width } = facts.frame(id);
    const line = Math.round(font.ascender) + Math.round(-font.descender);
    const over = Math.round(facts.case(id).scenes.light.text.baseline - font.ascender);
    const below = height - over - line;
    return {
      height,
      paddingStart: facts.text(id).x,
      paddingEnd: width - titleRect.x - titleRect.width,
      paddingTop: Math.max(0, over - below),
      paddingBottom: Math.max(0, below - over),
    };
  });
  return [{ if: [variant], style: { borderRadius: 0, ...style, ...regular } }, ...entries.map((entry) => ({ if: [variant, ...entry.if], style: entry.style }))];
}
const BARE = { background: "#00000000", boxShadow: "none" };

/// A bezeled field. Its 1-point border lies outside the frame, as a spread shadow does. Its
/// words start where the host measured them: AppKit's text container keeps a padding inside
/// the title rect, which no API of the cell answers.
export function field(facts, kind = "text-field", token = "fieldBorder") {
  const id = (size, ...states) => [kind, size, ...states].join("-");
  const { regular, entries } = sized((size) => {
    const cell = facts.cell(id(size));
    return {
      height: facts.frame(id(size)).height,
      paddingStart: facts.text(id(size))?.x ?? cell.titleRect.x,
      paddingEnd: cell.titleRect.x,
      fontSize: cell.font.pointSize,
    };
  });
  // The border starts one point outside the frame; the field's own corner is one less.
  const corner = radiusAt(facts.probe(id("regular"), "edgeStart") + 1) - 1;
  return {
    source: "field",
    // The rounded bezel is the one a field has without a word for it, and a field that shows its
    // placeholder is the same field.
    plain: [...plain(entries), "rounded", "placeholder"],
    open: [{ if: ["focused"], what: "The focus ring and the text cursor" }],
    root: {
      name: "field",
      source: "measured",
      style: {
        alignItems: "center",
        width: "fill",
        color: textColor(facts, id("regular"), "$text"),
        background: "$textBackground",
        borderRadius: corner,
        boxShadow: `0px 0px 0px 1px ${facts.color(token, id("regular"), "border")}`,
        ...regular,
      },
      when: [...entries, ...(facts.cases[id("regular", "disabled")] ? [{ if: ["disabled"], style: { color: "$disabledControlText" } }] : [])],
      parts: [
        selectable(text("text", "text")),
        // A placeholder shows where there is no text.
        { name: "placeholder", style: { whiteSpace: "nowrap", color: "$placeholderText" }, when: [{ if: ["slot:text"], style: { display: "none" } }], slot: "placeholder" },
        text("content", "content"),
      ],
    },
  };
}

/// A text or password field. In dark, AppKit draws its outline brighter at the corners than
/// along the sides, most at the extra-large size; the model has no outline whose color changes
/// along it.
export function textField(facts, kind = "text-field") {
  const look = field(facts, kind);
  if (kind === "text-field") {
    const line = facts.color("fieldLine", "text-field.bordered-regular", "line");
    look.root.when.push(...plainer(facts, kind, "borderless", BARE), ...plainer(facts, kind, "bordered", { boxShadow: `inset 0px 0px 0px 1px ${line}` }));
  }
  look.open = [
    ...look.open,
    { if: ["variant:borderless"], what: "Whether the field fills its ground, which the control does not state" },
    {
      if: ["scheme:dark", "!variant:borderless|bordered"],
      what: "The outline brightens at the corners; an outline whose color changes along its length is not modeled",
    },
  ];
  return look;
}

/// A password field. AppKit draws bullets of its own for its text; the bullet of the system font
/// has the same shape, so the text is written in the size whose bullet is as large, at the
/// distance and height the host measured.
export function passwordField(facts) {
  const look = textField(facts, "password-field");
  const id = (size) => `password-field-${size}`;
  const { regular, entries } = sized((size) => {
    const [marks, bullet] = [facts.probe(id(size), "bullets").reach, facts.probe(id(size), "fontBullet")];
    const count = facts.case(id(size)).texts.string.length;
    const start = facts.cell(id(size)).titleRect.x;
    return {
      fontSize: bullet.fontSize,
      letterSpacing: round((marks.width - bullet.width) / (count - 1) - bullet.advance),
      marginStart: round(marks.x - start - bullet.left),
      top: round(marks.y + marks.height / 2 - facts.frame(id(size)).height / 2 - (bullet.centre - bullet.middle)),
    };
  });
  look.root.style.color = facts.color("bullets", id("regular"), "bullets", "color");
  const written = look.root.parts.find((part) => part.name === "text");
  Object.assign(written, {
    source: "measured",
    style: { ...written.style, position: "relative", textMask: "disc", lineHeight: facts.frame(id("regular")).height, ...regular },
    when: [...(written.when ?? []), ...entries],
  });
  return look;
}

/// A label: text with AppKit's two-point inset on each side.
export function label(facts) {
  const id = (size) => ["text-label", size].join("-");
  const { regular, entries } = sized((size) => ({
    paddingX: facts.case(id(size)).geometry.alignmentRectInsets.left,
    fontSize: facts.cell(id(size)).font.pointSize,
  }));
  const { fontSize, ...room } = regular;
  // In a row of a table a label has the ink of the row, and that of a cell view its font too.
  const inRow = ["small", "large"].map((size) => ({ if: [`has:in-${size}-row`], style: { fontSize: facts.case(`table-${size}-rows`).parts.font.pointSize } }));
  return {
    source: "field",
    plain: plain(entries),
    root: {
      name: "text",
      style: room,
      when: [{ if: ["!has:in-row"], style: { color: "$label" } }, { if: ["!has:in-group"], style: { fontSize } }, ...entries, ...inRow],
      parts: [text("text", "text"), text("content", "content")],
    },
  };
}


/// A search field: a capsule field whose text starts after the magnifier, where AppKit's
/// `searchTextRect` says, plus the padding the text container keeps.
export function search(facts) {
  const look = field(facts, "search-field", "searchBorder");
  const id = (size, ...states) => ["search-field", size, ...states].join("-");
  const start = sized((size) => {
    const height = facts.frame(id(size)).height;
    const from = facts.text(id(size))?.x ?? facts.case(id(size)).parts.searchTextRect.x;
    return { paddingStart: from, borderRadius: height / 2 };
  });
  look.source = "search";
  look.plain = plain([...start.entries, ...look.root.when.filter((entry) => entry.if[0]?.startsWith("size:"))]);
  look.open = [...look.open, DRAWN("The magnifier"), { if: ["slot:text"], ...DRAWN("The clear button") }];
  Object.assign(look.root.style, { position: "relative", ...start.regular });
  look.root.parts = [
    ...markParts(facts, {
      name: "magnifier",
      id,
      probe: "magnifier",
      draw: (mark) => magnifier(mark, "drawn"),
      style: { color: facts.color("magnifier", id("regular"), "magnifier", "color") },
      when: [{ if: ["disabled"], style: { color: facts.color("magnifierDisabled", id("regular", "disabled"), "magnifier", "color") } }],
    }),
    ...look.root.parts,
    clearButton(facts),
  ];
  look.root.when = [...look.root.when, ...start.entries];
  return look;
}

/// The button that empties a search field once something is typed: a disc at its end, in the color of
/// the magnifier, and a cross that shows the field through it.
export function clearButton(facts) {
  const id = (size, ...states) => ["search-field-text", size, ...states].join("-");
  const disc = sized((size) => {
    const { x, y, width, height } = facts.probe(id(size), "clear");
    return { right: round(facts.frame(id(size)).width - x - width), top: y, width, height, borderRadius: width / 2 };
  });
  const paler = facts.color("magnifierDisabled", id("regular", "disabled"), "clear", "color");
  return {
    name: "clear",
    source: "measured",
    only: ["slot:text", "!variant:toolbar"],
    style: { position: "absolute", background: facts.color("magnifier", id("regular"), "clear", "color"), ...disc.regular },
    when: [...disc.entries, { if: ["disabled"], style: { background: paler } }, { if: ["variant:sidebar"], style: { background: "$sidebarSearchMark" } }],
    parts: markParts(facts, {
      name: "clear-cross",
      id,
      probe: "cross",
      draw: (mark) => cross(mark, "drawn"),
      origin: (size) => facts.probe(id(size), "clear"),
      style: { color: "$textBackground" },
      when: [{ if: ["variant:sidebar"], style: { color: "$sidebarSearchFill" } }],
    }),
  };
}

/// The search field on the glass of a sidebar, a darker shape without a line around it.
export function inSidebar(look, facts) {
  const color = (token, probe) => facts.color(`sidebarSearch${token}`, "split-view-search", ...probe);
  look.root.when.push({ if: ["variant:sidebar"], style: { background: color("Fill", ["searchFill"]), boxShadow: "none" } });
  const dressed = { magnifier: color("Mark", ["searchMark", "color"]), placeholder: color("Hint", ["searchWords", "color"]) };
  for (const part of look.root.parts)
    if (dressed[part.name]) part.when = [...(part.when ?? []), { if: ["variant:sidebar"], style: { color: dressed[part.name] } }];
  return look;
}

/// A combo box: a field with its arrow button at the end, a filled rounded box with a
/// chevron down, where the host measured them in each size.
export function combo(facts) {
  const look = field(facts, "autocomplete-field");
  const id = (size, ...states) => ["autocomplete-field", size, ...states].join("-");
  const fill = facts.color("comboButton", id("regular"), "button", "color");
  const fillDisabled = facts.color("comboButtonDisabled", id("regular", "disabled"), "button", "color");
  const arrow = facts.color("comboArrow", id("regular"), "arrow", "color");
  const arrowDisabled = facts.color("comboArrowDisabled", id("regular", "disabled"), "arrow", "color");
  look.source = "combo";
  // In dark at the two small sizes AppKit draws bright bands above and below the box,
  // outside the bezel the host measures; no probe gives their geometry.
  const bands = ["mini", "small"].map((size) => ({
    if: [`size:${size}`, "scheme:dark"],
    what: "The bright bands AppKit draws above and below the box; the host measures no geometry for them",
  }));
  look.open = [...look.open, DRAWN("The arrow"), ...bands];
  look.root.style.position = "relative";
  look.root.when.push(...plainer(facts, "autocomplete-field", "borderless", BARE));
  const bezeled = (part) => ({ ...part, only: ["!variant:borderless", ...part.only] });
  look.root.parts = [
    ...look.root.parts,
    ...arrows(facts, "autocomplete-field.borderless", { upArrow: "up", downArrow: "down" }, "comboPlainArrow", {}, ["variant:borderless"]),
    ...[
      ...boxParts(facts, {
        name: "button",
        id,
        probe: "button",
        atEnd: true,
        style: { background: fill },
        when: [{ if: ["disabled"], style: { background: fillDisabled } }],
      }),
      ...markParts(facts, {
        name: "arrow",
        id,
        probe: "arrow",
        atEnd: true,
        draw: (mark) => chevron(mark, "down", "drawn"),
        style: { color: arrow },
        when: [{ if: ["disabled"], style: { color: arrowDisabled } }],
      }),
    ].map(bezeled),
  ];
  return look;
}
