// The bar of UIFindInteraction over a text: a button that ends the search, the field on glass
// with its magnifier, and the arrows to the words before and after.
import { chevron, cross, disc, magnifier, round, uikitFont as font, uikitGlass as glassEdge, uikitInk as ink, uikitLabel as label, uikitPlaced as placed, uikitTinted as tinted, uikitType as type, uikitOpen as unmeasured } from "../../../target/look-tools/look-facts.cjs";

const BAR = "find-bar";
/// The place of the field in the bar, as its view answers: the glass covers all of it.
const FIELD = { x: 76, y: 4, width: 332.5, height: 36 };
const ORIGIN = { x: 0, y: 0 };

/// The magnifier with all of its handle, whose end is read apart from the arrow above it.
function glass(facts) {
  const [lens, handle] = [facts.probe(BAR, "magnifier"), facts.probe(BAR, "handle")];
  return { ...lens, width: round(handle.x + handle.width - lens.x) };
}

/// A mark of the bar at its place, in the color it has there. `edge` names the side of the bar it
/// keeps its distance to.
function mark(facts, name, draw, from, color, edge, found = facts.probe(BAR, name)) {
  const part = placed(facts, `find-${name}`, found, draw(found), from);
  const { left, ...style } = part.style;
  return { ...part, style: { ...(edge === undefined ? { left } : { right: round(edge - found.x - found.width) }), ...style, color } };
}

/// The colors of one extent of the bar.
const colors = (facts, name) => ({ light: facts.probe(BAR, name).color, dark: facts.probe(BAR, name, "dark").color });

function field(facts) {
  const end = FIELD.x + FIELD.width;
  const place = label(facts, BAR, "Find");
  const dark = facts.color("findMark", BAR, "magnifier", "color");
  const words = { whiteSpace: "nowrap", lineHeight: place.frame.height, marginTop: round(2 * (place.frame.y - FIELD.y) + place.frame.height - FIELD.height) };
  return {
    name: "field",
    style: {
      position: "absolute", left: FIELD.x, right: round(facts.frame(BAR).width - end), top: FIELD.y, height: FIELD.height, borderRadius: FIELD.height / 2,
      alignItems: "center", paddingStart: round(place.frame.x - FIELD.x), background: facts.color("findField", BAR, "field", "color"),
      ...glassEdge(facts, "findLight", colors(facts, "top"), colors(facts, "field")),
    },
    parts: [
      mark(facts, "magnifier", (found) => magnifier(found, "drawn"), FIELD, dark, undefined, glass(facts)),
      mark(facts, "menu", (found) => chevron(found, "down", "drawn"), FIELD, dark),
      { name: "text", style: { ...words, ...font(place), color: "$label" }, slot: "text" },
      { name: "placeholder", only: ["!slot:text"], style: { ...words, ...type(facts, "findPlaceholder", place) }, text: "Find" },
      mark(facts, "clear", (found) => disc(found, "drawn"), FIELD, facts.color("findClear", BAR, "clear", "color"), end),
      mark(facts, "cross", (found) => cross(found, "drawn"), FIELD, "$findField", end),
    ],
  };
}

export function findBar(facts) {
  const { width } = facts.frame(BAR);
  const done = label(facts, BAR, "Done");
  const line = facts.probe(BAR, "lineStart");
  const step = (name, direction) => mark(facts, name, (found) => chevron(found, direction, "drawn"), ORIGIN, tinted(facts, "findStep", BAR, name, "color"), width);
  return {
    source: "find",
    open: [
      { what: "The glass material: its blur; one measured fill is drawn, with the light along its edge" },
      { what: "The marks are our own drawing from plain geometry at the measured box and stroke" },
      { what: "How many words are found, which stands before the button that clears the field" },
      unmeasured("The second field, with the words to put in place of the found ones", "has:replaces"),
    ],
    root: {
      name: "bar",
      source: "measured",
      style: { position: "relative", width: "fill", height: round(line.y + line.height), background: "$systemBackground" },
      parts: [
        { name: "done", style: { position: "absolute", left: done.frame.x, top: done.frame.y, lineHeight: done.frame.height, whiteSpace: "nowrap", ...font(done), color: ink(facts, "findDone", done, { author: "accentColor" }) }, text: "Done" },
        field(facts),
        step("previous", "up"),
        step("next", "down"),
        { name: "line", style: { position: "absolute", left: 0, right: 0, bottom: 0, height: line.height, background: facts.color("findLine", BAR, "lineStart", "color") } },
      ],
    },
  };
}
