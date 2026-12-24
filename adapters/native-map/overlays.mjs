// Content that a widget shows over the screen or next to itself: a dialog, a sheet, a drawer,
// a tooltip, a bar at an edge. The place is a box of its own around the content, in declarations of the model.

const SIDES = ["top", "right", "bottom", "left"];
const fill = [["position", "fixed"], ...SIDES.map((side) => [side, 0]), ["display", "flex"]];
const PLACES = {
  // Over the screen, with the content at one of its places.
  center: [...fill, ["alignItems", "center"], ["justifyContent", "center"]],
  bottom: [...fill, ["alignItems", "end"], ["justifyContent", "center"]],
  start: [...fill, ["alignItems", "stretch"], ["justifyContent", "start"]],
  screen: [...fill, ["alignItems", "stretch"], ["justifyContent", "stretch"]],
  // Next to the widget that it belongs to, which is the box around it, or under its content.
  above: [["position", "absolute"], ["bottom", "100%"], ["left", 0]],
  below: [["position", "absolute"], ["top", "100%"], ["left", 0]],
  // The same with its middle over that of the widget.
  "above-middle": [["position", "absolute"], ["bottom", "100%"], ["left", "50%"], ["transform", { kind: "transforms", operations: [{ translate: { x: { value: -50, unit: "percent" }, y: { value: 0, unit: "dp" } } }] }]],
  before: [["position", "absolute"], ["right", "100%"], ["top", 0]],
  after: [["position", "absolute"], ["left", "100%"], ["top", 0]],
  // From the top of the widget down, onto it.
  onto: [["position", "absolute"], ["top", 0], ["left", 0]],
  // The same with their right edges on one line.
  ontoRight: [["position", "absolute"], ["top", 0], ["right", 0]],
  behind: [["position", "absolute"], ...SIDES.map((side) => [side, 0]), ["display", "flex"], ["alignItems", "stretch"]],
  // The same with the content as large as the widget.
  filled: [["position", "absolute"], ...SIDES.map((side) => [side, 0]), ["direction", "overlay"]],
  // Over all that the widget shows, but under what stands around it, such as a scrim on a page.
  over: [["position", "absolute"], ...SIDES.map((side) => [side, 0]), ["display", "flex"], ["alignItems", "stretch"]],
};
export const OVERLAY_PLACES = Object.keys(PLACES);

/** The box at `place` that holds `items`. */
export const overlay = (place, items) => ({ type: "overlay", declares: PLACES[place], children: items });

/** The place of a menu in the window: under the start of its `anchor` when it has room there, else
 * under its end, else over it, with `margins` to the edges of the window. One that is `asWide` as
 * its anchor is under or over it. */
export function menuPlace({ margins, asWide, anchor }) {
  const place = asWide ? ["block-end center", "flip-block"] : ["block-end span-inline-end", "flip-inline, flip-block, flip-block flip-inline"];
  const declares = [["position", "fixed"], ["topLayer", "painted"], ["placementAnchor", anchor], ["placementArea", place[0]], ["placementFallbacks", place[1]], ...(asWide ? [["width", { kind: "length", value: 100, unit: "percent" }]] : [])];
  return { type: "overlay", declares: [...declares, ...Object.entries(margins).map(([side, value]) => [`placementMargin${side}`, { kind: "length", value, unit: "px" }])] };
}

// The edges a bar can stand at: the direction of the box, and whether the bar comes first.
const EDGES = { top: ["column", true], bottom: ["column", false], leading: ["row", true], trailing: ["row", false] };
const ALIGNED = { top: "start", leading: "start", center: "center", bottom: "end", trailing: "end", fill: "stretch" };

const roomFor = (view, least) => ({ type: "room", declares: [["grow", 1], ["shrink", 1], [least, 0]], children: [view] });

/** A view and the bar that takes room from it at one of its edges, `gap` points away.
 * `undefined` for an edge or an alignment that is not one of the names. */
export function beside(view, bar, { edge, alignment = "center", gap }) {
  const [direction, first] = EDGES[edge] ?? [];
  const across = ALIGNED[alignment];
  if (!direction || !across || !Number.isFinite(gap)) return;
  const room = roomFor(view, direction === "row" ? "minWidth" : "minHeight");
  const held = { type: "bar", declares: [["alignSelf", across]], children: bar };
  const declares = [["display", "flex"], ["direction", direction], ["gap", gap]];
  return { type: "beside", declares, children: first ? [held, room] : [room, held] };
}

/** A view between the bars over and under it, which run from the top down. Each is as wide as
 * the view, with `inset` points around it: above and below, and at its sides. A bar whose
 * argument `insetBy` is false has none. */
export function between(view, { top = [], bottom = [], inset: [above, aside], insetBy }) {
  const padding = [["paddingTop", above], ["paddingBottom", above], ["paddingStart", aside], ["paddingEnd", aside]];
  const bar = (item) => ({ type: "bar", declares: [["alignSelf", "stretch"], ...(item.arguments?.[insetBy] === false ? [] : padding)], children: [item] });
  const declares = [["display", "flex"], ["direction", "column"], ["grow", 1]];
  return { type: "beside", declares, children: [...top.map(bar), roomFor(view, "minHeight"), ...bottom.map(bar)] };
}

// The nine alignments of SwiftUI by name: where the content stands along and across.
const [ALONG, ACROSS] = [{ Leading: "start", "": "center", Trailing: "end" }, { top: "start", center: "center", bottom: "end" }];
const CORNERS = Object.fromEntries(Object.entries(ACROSS).flatMap(([name, across]) => Object.entries(ALONG).map(([side, along]) => [name === "center" && side ? side.toLowerCase() : name + side, [along, across]])));

/** The box as large as the one around it that holds `items` at one of these alignments, all on each
 * other's middle. `undefined` for an alignment that is not one of the names. */
export function aligned(items, alignment = "center", { position = "absolute", fills = () => false } = {}) {
  const [justify, align] = CORNERS[alignment] ?? [];
  if (!justify) return;
  const whole = items.some(fills) ? [["width", "100%"], ["height", "100%"]] : [];
  const middle = [["direction", "overlay"], ["justifyContent", "center"], ["alignItems", "center"], ...whole];
  const held = items.length > 1 ? [{ type: "stack", declares: middle, children: items }] : items;
  const room = [["position", position], ...SIDES.map((side) => [side, 0]), ["display", "flex"]];
  return { type: "overlay", declares: [...room, ["justifyContent", justify], ["alignItems", align]], children: held };
}

/** A view with `items` over it or `behind` it, in the room that the view has. They stand on each
 * other's middle and are aligned as one, measured with `ImageRenderer` on macOS 26.5. One that
 * `fills` its room, such as a color, makes all of them as large. The room is that of the
 * `screen` for the background of a container. `undefined` for an alignment that is not one of
 * the names, such as one of a text's baselines. */
export function layered(view, items, { place, alignment, fills }) {
  const layer = aligned(items, alignment, { position: place === "screen" ? "fixed" : "absolute", fills });
  if (!layer) return;
  const own = place === "screen" ? [] : [["position", "relative"]];
  if (place === "front") return { declares: own, children: [view, layer] };
  return { declares: own, children: [layer, { type: "content", declares: [["position", "relative"]], children: [view] }] };
}

/** A view at one of the nine places of the whole room around it, or nothing for another name. */
export function standing(view, alignment) {
  const [justify, align] = CORNERS[alignment] ?? [];
  return justify && { type: "place", declares: [["display", "flex"], ["width", "100%"], ["height", "100%"], ["justifyContent", justify], ["alignItems", align]], children: [view] };
}

/** Whether the content of an overlay needs its widget as the box it is placed in. */
export const isAnchored = (place) => PLACES[place][0][1] === "absolute";
