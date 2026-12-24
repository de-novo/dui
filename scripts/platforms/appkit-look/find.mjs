// The find bar over a text: small controls in a row, and a second row to replace what is found.
import { chevron, cross, magnifier } from "../shapes.mjs";
import { round } from "./facts.mjs";
import { radiusAt } from "./fields.mjs";
import { DRAWN } from "./marks.mjs";
import { corner } from "./splits.mjs";

const BAR = "find-bar";
const REPLACE = "find-bar-replace";
const GAP = 8;
const ROOM = 6;

const TEXT = "find-bar-text";

/// A mark of the case `id` where the host measured it, inside the part that begins at `from`.
function mark(facts, name, draw, from, color, id = BAR) {
  const found = facts.probe(id, name);
  facts.glyph(`find-${name}`, draw(found));
  return { name, source: "measured", glyph: `find-${name}`, style: { ...at(found, from), color } };
}
const at = (found, from) => ({ position: "absolute", left: round(found.x - from.x), top: round(found.y - from.y), width: found.width, height: found.height });
const arrow = (facts, name, direction, from, color) => mark(facts, name, (found) => chevron(found, direction, "drawn"), from, color);

/// The box of a field, which reaches a point and a half over the edge of its place.
function box(facts, id, probe) {
  const { height } = facts.probe(id, probe);
  return {
    position: "relative", grow: 1, minWidth: 0, height, alignItems: "center", marginStart: -1, marginEnd: -1, border: 1, fontSize: 11,
    borderColor: facts.color("findFieldBorder", BAR, "fieldBorder"), background: facts.color("findField", BAR, "fieldFill"), color: "$controlText", paddingBottom: 1,
  };
}

/// The button that clears the field, at its end.
function clear(facts, field) {
  const found = facts.probe(TEXT, "clear");
  return {
    name: "clear",
    source: "measured",
    only: ["slot:text"],
    style: { ...at(found, field), left: "auto", right: round(field.x + field.width - 2 - found.x - found.width), borderRadius: found.width / 2, background: facts.color("findMark", BAR, "magnifier", "color") },
    parts: [mark(facts, "cross", (x) => cross(x, "drawn"), found, "$findField", TEXT)],
  };
}

const placeholder = (text) => ({ name: "placeholder", style: { color: "$placeholderText" }, text });

/// The field for what is looked for: a capsule with a magnifier that opens a menu.
function find(facts) {
  const frame = facts.probe(BAR, "field");
  const field = { x: frame.x + 1, y: frame.y + 1, width: frame.width };
  const color = facts.color("findMark", BAR, "magnifier", "color");
  const start = facts.probe(BAR, "placeholder").x - 1 - field.x;
  return {
    name: "field",
    source: "measured",
    style: { ...box(facts, BAR, "field"), paddingStart: start, borderRadius: frame.height / 2 },
    parts: [
      mark(facts, "magnifier", (found) => magnifier(found, "drawn"), field, color),
      arrow(facts, "menuArrow", "down", field, color),
      { name: "text", style: { whiteSpace: "nowrap" }, slot: "text" },
      { ...placeholder("Find"), only: ["!slot:text"] },
      clear(facts, field),
    ],
  };
}

/// The two buttons that step through what is found, dim while nothing is.
function steps(facts) {
  const track = facts.probe(BAR, "track");
  const line = facts.probe(BAR, "between");
  const color = facts.color("findStep", BAR, "previous", "color");
  return {
    name: "steps",
    source: "measured",
    style: { position: "relative", shrink: 0, width: track.width, height: track.height, borderRadius: corner(facts, BAR, "track", 4, "light"), background: "$segmentTrack" },
    parts: [
      arrow(facts, "previous", "left", track, color),
      { name: "line", source: "measured", style: { position: "absolute", left: line.x - track.x, top: "50%", marginTop: round(-line.height / 2), width: line.width, height: round(line.height), background: "$segmentLine" } },
      arrow(facts, "next", "right", track, color),
    ],
  };
}

const small = (kind, more) => ({ kind, size: "small", inherit: ["inactive"], ...more });
const segment = (label) => ({ name: "segment", style: { alignSelf: "stretch", direction: "column", justifyContent: "center" }, use: small("segment", { texts: { label } }) });

export function findBar(facts) {
  const { width } = facts.frame(BAR);
  const track = facts.probe(REPLACE, "replaceTrack");
  const corners = corner(facts, REPLACE, "replaceTrack", 4, "light");
  const beside = facts.probe(BAR, "track").x;
  const checkbox = (state) => ({ name: "replace", only: [state.length ? "has:replaces" : "!has:replaces"], style: { shrink: 0 }, use: small("checkbox", { state, texts: { label: "Replace" } }) });
  return {
    source: "find",
    open: [DRAWN("The arrows"), { what: "The titles in another language than English: AppKit writes them itself" }],
    root: {
      name: "bar",
      source: "measured",
      style: { direction: "column", width: "fill", paddingY: ROOM, gap: 4, position: "relative", background: "$textBackground" },
      parts: [
        {
          name: "find",
          style: { alignItems: "center", gap: GAP, paddingX: GAP, height: facts.probe(BAR, "track").height },
          parts: [
            find(facts),
            steps(facts),
            { name: "done", style: { shrink: 0 }, use: small("button", { texts: { label: "Done" } }) },
            checkbox([]),
            checkbox(["checked"]),
          ],
        },
        {
          name: "replacing",
          source: "measured",
          only: ["has:replaces"],
          style: { alignItems: "center", gap: GAP, paddingStart: GAP, height: 22 },
          parts: [
            { name: "with", source: "measured", style: { ...box(facts, REPLACE, "replaceField"), paddingStart: 6, borderRadius: round(radiusAt(facts.probe(REPLACE, "replaceEdge") - facts.probe(REPLACE, "replaceField").x)) }, parts: [placeholder("Replace")] },
            { name: "buttons", source: "measured", style: { shrink: 0, height: track.height, width: track.width, marginEnd: width - beside - track.width, borderRadius: corners, background: "$segmentTrack", alignItems: "center" }, parts: [segment("Replace"), { name: "line", style: { width: 1, height: round(facts.probe(BAR, "between").height), background: "$segmentLine" } }, segment("All")] },
          ],
        },
        { name: "line", source: "measured", style: { position: "absolute", left: 0, right: 0, bottom: 0, height: 1, background: facts.color("findLine", BAR, "line", "color") } },
      ],
    },
  };
}

/// How far a sheet that takes the height of its window stays from the edges of that.
const SHEET_EDGE = 20;

/// A sheet with an app's own content, as large as that, and with what the app puts behind it. It
/// offers the content some room: views that take all they are offered are `wide` and `high`.
export function sheet(facts) {
  const size = (name) => facts.frame(`bottom-sheet-${name}`);
  const small = size("small");
  return {
    source: "sheet",
    open: [{ what: "The round corners, the shadow and the place of a sheet, which the window server gives it" }],
    root: {
      name: "sheet",
      source: "measured",
      style: { position: "relative", direction: "column", background: "$window", color: "$label", minWidth: small.width, minHeight: small.height },
      when: [
        { if: ["has:wide"], style: { width: size("wide").width } },
        { if: ["has:wide", "has:page"], style: { width: size("page").width } },
        { if: ["has:high", "has:form"], style: { height: size("form").height } },
        { if: ["has:high", "has:page"], style: { alignSelf: "stretch", marginTop: SHEET_EDGE, marginBottom: SHEET_EDGE } },
      ],
      parts: [
        { name: "backdrop", style: { position: "absolute", inset: 0, direction: "column" }, slot: "background", stretch: true },
        {
          name: "content",
          // Content smaller than the smallest sheet stands in its middle.
          style: { position: "relative", direction: "column", grow: 1, alignItems: "center", justifyContent: "center" },
          when: [{ if: ["has:wide"], style: { alignItems: "stretch" } }, { if: ["has:high"], style: { justifyContent: "start" } }],
          slot: "content",
        },
      ],
    },
  };
}
