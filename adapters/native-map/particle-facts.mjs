// A Core Animation emitter layer as the `particles` of an element. Apple documents the names;
// what each does was measured on macOS 26.5 with `CARenderer`, which draws a layer of any
// moment into a texture:
//
// - The layer's `birthRate` and `spin` multiply those of its own cells, and its `velocity` and
//   `lifetime` those of the cells inside them too. `scale` reaches those through their parents.
// - A range spreads evenly to both sides of its value by half of itself. `emissionRange` is the
//   angle of a cone in space around the direction, from its axis to its side.
// - Angles are radians. In a layer whose y axis points down, `emissionLongitude` runs clockwise
//   from the right, and `emissionLatitude` away from the viewer.
// - The picture is multiplied by the color. `contentsRect` cuts out a part at its share of the
//   size, and the pixels at the edge go on past the picture. Without a picture a cell draws
//   nothing, but still sets its own cells free.
// - `magnificationFilter` and `minificationFilter` are followed; `trilinear` reads smaller
//   copies. `minificationFilterBias` changed no pixel with any filter.
// - `renderMode` orders the particles of one cell: `unordered` as `oldestFirst`. `additive` adds
//   the light of particles over each other, not that of what lies below the layer.
// - `preservesDepth` makes particles face the viewer at their own size.
import { imageSource } from "./particle-pictures.mjs";

const degrees = (radians) => (radians * 180) / Math.PI;
const isNumber = (value) => Number.isFinite(value);

// CAEmitterLayerEmitterShape. A circle and a ball have the radius `emitterSize.width`; a line
// has that length around the position.
const SHAPES = {
  point: () => ({ shape: "point" }),
  line: ([width]) => ({ shape: "line", width }),
  rectangle: ([width, height]) => ({ shape: "rectangle", width, height }),
  cuboid: ([width, height], depth) => ({ shape: "box", width, height, depth }),
  circle: ([radius]) => ({ shape: "ellipse", width: radius * 2, height: radius * 2 }),
  sphere: ([radius]) => ({ shape: "ball", width: radius * 2, height: radius * 2, depth: radius * 2 }),
};
const MODES = { volume: {}, outline: { outline: true }, surface: { on: "sides" }, points: { on: "corners" } };
const ORDERS = {
  unordered: {},
  oldestFirst: {},
  oldestLast: { order: "newest-first" },
  backToFront: { order: "farthest-first" },
  additive: { additive: true },
};

const NUMBERS = {
  lifetimeRange: ["lifetimeRange"],
  velocityRange: ["speedRange"],
  emissionLongitude: ["direction", degrees],
  emissionLatitude: ["elevation", (radians) => -degrees(radians)],
  emissionRange: ["cone", degrees],
  xAcceleration: ["accelerationX"],
  yAcceleration: ["accelerationY"],
  zAcceleration: ["accelerationZ"],
  scaleRange: ["scaleRange"],
  scaleSpeed: ["scaleSpeed"],
  spinRange: ["spinRange", degrees],
};
const CHANNELS = ["red", "green", "blue", "alpha"];
const PICTURE = ["contents", "contentsScale", "contentsRect", "magnificationFilter", "minificationFilter", "minificationFilterBias"];
const CELL = new Set([
  "birthRate", "lifetime", "velocity", "spin", "scale", "color", "emitterCells", "isEnabled", "enabled", "name",
  ...PICTURE,
  ...Object.keys(NUMBERS),
  ...CHANNELS.flatMap((channel) => [channel + "Range", channel + "Speed"]),
]);
const LAYER = new Set([
  "emitterCells", "emitterPosition", "emitterZPosition", "emitterSize", "emitterDepth", "emitterShape", "emitterMode", "renderMode",
  "preservesDepth", "seed", "birthRate", "lifetime", "scale", "velocity", "spin", "yAxis",
]);
const INNER = ["velocity", "lifetime"];

const live = (cells) => (cells ?? []).map((cell) => cell.arguments ?? cell).filter((cell) => cell.isEnabled !== false && cell.enabled !== false);

/** The size and picture of a particle, or undefined without the size of the picture. */
function look({ contents, contentsScale = 1, ...given }, unresolved) {
  const picture = contents?.arguments ?? contents;
  if (picture === null || (picture === undefined && given.emitterCells?.length)) return { width: 0, height: 0 };
  const pixels = [picture?.width, picture?.height];
  if (!pixels.every((side) => isNumber(side) && side > 0) || !(contentsScale > 0)) return;
  const [width, height] = pixels.map((side) => side / contentsScale);
  const source = imageSource(picture, { ...given, pixels });
  if (source) return { width, height, picture: source };
  unresolved.push("contents");
  return { width, height };
}

function cellOf(given, layer, unresolved) {
  const shown = look(given, unresolved);
  if (!shown) return;
  for (const name of Object.keys(given)) if (!CELL.has(name)) unresolved.push(name);
  const times = (name, fallback) => (given[name] ?? fallback) * (layer[name] ?? 1);
  const cell = {
    rate: times("birthRate", 0),
    lifetime: times("lifetime", 0),
    speed: times("velocity", 0),
    spin: degrees(times("spin", 0)),
    scale: times("scale", 1),
    width: shown.width,
    height: shown.height,
    // The default color of a cell is opaque white.
    color: (given.color ?? [255, 255, 255, 255]).map((channel) => channel / 255),
  };
  for (const [name, [target, convert = (value) => value]] of Object.entries(NUMBERS))
    if (given[name]) cell[target] = convert(given[name]);
  for (const [suffix, target] of [["Range", "colorRange"], ["Speed", "colorSpeed"]]) {
    const channels = CHANNELS.map((channel) => given[channel + suffix] ?? 0);
    if (channels.some(Boolean)) cell[target] = channels;
  }
  if (!Object.values(cell).flat().every(isNumber) || cell.rate < 0 || cell.lifetime < 0) return;
  if (shown.picture) cell.picture = shown.picture;
  const inner = live(given.emitterCells);
  if (!inner.length) return cell;
  // A direction is measured from the way of the parent. Core Animation draws neither the cell
  // nor what is inside it when that one stands still.
  if (!cell.speed && !cell.speedRange) unresolved.push("emitterCells");
  const factors = Object.fromEntries(INNER.map((name) => [name, layer[name]]));
  cell.cells = inner.map((one) => cellOf(one, factors, unresolved));
  return cell.cells.includes(undefined) ? undefined : cell;
}

const own = (table, name) => (Object.hasOwn(table, name) ? table[name] : undefined);

/** `{particles, unresolved}` for the properties of a `CAEmitterLayer`, or undefined. A layer of
 * AppKit whose y axis points up has its place and angles from below, and is reported. */
export function particles(given, platform) {
  const unresolved = [];
  const [x, y] = given.emitterPosition ?? [0, 0];
  const { emitterZPosition: z = 0, emitterDepth: depth = 0 } = given;
  const shape = own(SHAPES, given.emitterShape ?? "point")?.(given.emitterSize ?? [0, 0], depth);
  const mode = own(MODES, given.emitterMode ?? "volume");
  const order = own(ORDERS, given.renderMode ?? "unordered");
  if (!shape || !mode || !order || ![x, y, z, depth].every(isNumber)) return;
  const cells = live(given.emitterCells).map((cell) => cellOf(cell, given, unresolved));
  if (cells.includes(undefined)) return;
  for (const name of Object.keys(given)) if (!LAYER.has(name)) unresolved.push(name);
  if (platform === "macos" && given.yAxis !== "down") unresolved.push("yAxis");
  const faces = given.preservesDepth ? { facesViewer: true } : {};
  const system = { x, y, ...(z && { z }), ...shape, ...mode, ...order, ...faces, seed: given.seed ?? 0, cells };
  return { particles: system, unresolved: [...new Set(unresolved)] };
}
