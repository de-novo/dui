// Text fields and labels.
import { round, sized } from "./facts.mjs";
import { plain, text, without } from "./shared.mjs";
import { DRAWN, markParts } from "./marks.mjs";
import { magnifier } from "../shapes.mjs";

/// The radius of a circle whose edge, half a point inside its top, lies `inset` points
/// from where the circle's box begins: r − √(r − ¼) = inset.
function radiusAt(inset) {
  let radius = inset;
  for (let step = 0; step < 50; step++) radius = inset + Math.sqrt(Math.max(0, radius - 0.25));
  return round(radius);
}

/// A bezeled field. Its 1-point border lies outside the frame, as a spread shadow does.
export function field(facts, kind = "text-field", token = "fieldBorder") {
  const id = (size, ...states) => [kind, size, ...states].join("-");
  const { regular, entries } = sized((size) => {
    const cell = facts.cell(id(size));
    return { height: facts.frame(id(size)).height, paddingX: cell.titleRect.x, fontSize: cell.font.pointSize };
  });
  // The border starts one point outside the frame; the field's own corner is one less.
  const corner = radiusAt(facts.probe(id("regular"), "edgeStart") + 1) - 1;
  return {
    source: "field",
    plain: plain(entries),
    open: [{ if: ["focused"], what: "The focus ring and the text cursor" }],
    root: {
      name: "field",
      source: "measured",
      style: {
        alignItems: "center",
        width: "fill",
        color: "$text",
        background: "$textBackground",
        borderRadius: corner,
        boxShadow: `0px 0px 0px 1px ${facts.color(token, id("regular"), "border")}`,
        ...regular,
      },
      when: [...entries, { if: ["disabled"], style: { color: "$disabledControlText" } }],
      parts: [
        text("text", "text"),
        { name: "placeholder", style: { whiteSpace: "nowrap", color: "$placeholderText" }, slot: "placeholder" },
        text("content", "content"),
      ],
    },
  };
}

/// A label: text with AppKit's two-point inset on each side.
export function label(facts) {
  const id = (size) => ["text-label", size].join("-");
  const { regular, entries } = sized((size) => ({
    paddingX: facts.case(id(size)).geometry.alignmentRectInsets.left,
    fontSize: facts.cell(id(size)).font.pointSize,
  }));
  return {
    source: "field",
    plain: plain(entries),
    root: {
      name: "text",
      style: { color: "$label", ...regular },
      when: [...entries, { if: ["disabled"], style: { color: "$disabledControlText" } }],
      parts: [text("text", "text"), text("content", "content")],
    },
  };
}


/// A search field: a capsule field whose text starts after the magnifier, where AppKit's
/// `searchTextRect` says.
export function search(facts) {
  const look = field(facts, "search-field", "searchBorder");
  const id = (size) => ["search-field", size].join("-");
  const start = sized((size) => {
    const height = facts.frame(id(size)).height;
    return { paddingStart: facts.case(id(size)).parts.searchTextRect.x, borderRadius: height / 2 };
  });
  look.source = "search";
  look.plain = plain([...start.entries, ...look.root.when.filter((entry) => entry.if[0]?.startsWith("size:"))]);
  look.open = [...look.open, DRAWN("The magnifier")];
  Object.assign(look.root.style, { position: "relative", ...start.regular });
  look.root.parts = [
    ...markParts(facts, {
      name: "magnifier",
      id,
      probe: "magnifier",
      draw: (mark) => magnifier(mark, "drawn"),
      style: { color: facts.color("magnifier", id("regular"), "magnifier", "color") },
    }),
    ...look.root.parts,
  ];
  look.root.when = [...look.root.when, ...start.entries];
  return look;
}

/// A combo box: a field that AppKit fills like a button, with its arrow button at the end.
export function combo(facts) {
  const look = field(facts, "autocomplete-field");
  look.source = "combo";
  look.root.style.background = facts.color("comboFill", "autocomplete-field-regular", "background");
  look.open = [...look.open, { what: "The arrow button, a symbol AppKit draws" }];
  return look;
}
