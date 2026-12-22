// A Core Animation emitter layer as the `particles` of an element. The layer's `birthRate`,
// `lifetime`, `scale`, `velocity` and `spin` multiply those of its cells. Angles are radians,
// clockwise from the right in a layer whose y axis points down.
const degrees = (radians) => (radians * 180) / Math.PI;
const isNumber = (value) => Number.isFinite(value);

// CAEmitterLayerEmitterShape. A circle has the radius `emitterSize.width`; a line has that
// length around the position. A box and a ball keep their outline without the depth.
const SHAPES = {
  point: () => ({ shape: "point" }),
  line: ([width]) => ({ shape: "line", width }),
  rectangle: ([width, height]) => ({ shape: "rectangle", width, height }),
  cuboid: ([width, height]) => ({ shape: "rectangle", width, height }),
  circle: ([radius]) => ({ shape: "ellipse", width: radius * 2, height: radius * 2 }),
  sphere: ([radius]) => ({ shape: "ellipse", width: radius * 2, height: radius * 2 }),
};

const NUMBERS = {
  lifetimeRange: ["lifetimeRange"],
  velocityRange: ["speedRange"],
  emissionLongitude: ["direction", degrees],
  emissionRange: ["directionRange", degrees],
  xAcceleration: ["accelerationX"],
  yAcceleration: ["accelerationY"],
  scaleRange: ["scaleRange"],
  scaleSpeed: ["scaleSpeed"],
  spinRange: ["spinRange", degrees],
};
const CHANNELS = ["red", "green", "blue", "alpha"];
const CELL = new Set([
  "birthRate", "lifetime", "velocity", "spin", "scale", "color", "contents", "contentsScale", "isEnabled", "enabled", "name",
  ...Object.keys(NUMBERS),
  ...CHANNELS.flatMap((channel) => [channel + "Range", channel + "Speed"]),
]);
const LAYER = new Set([
  "emitterCells", "emitterPosition", "emitterSize", "emitterShape", "emitterMode", "renderMode", "seed",
  "birthRate", "lifetime", "scale", "velocity", "spin",
]);

function cellOf(given, layer, unresolved) {
  const { contents, contentsScale = 1 } = given;
  const size = contents?.arguments ?? contents;
  // The picture says how large a particle is; without it nothing is drawn.
  if (!isNumber(size?.width) || !isNumber(size?.height)) return;
  unresolved.push("contents");
  for (const name of Object.keys(given)) if (!CELL.has(name)) unresolved.push(name);
  const times = (name, fallback) => (given[name] ?? fallback) * (layer[name] ?? 1);
  const cell = {
    rate: times("birthRate", 0),
    lifetime: times("lifetime", 0),
    speed: times("velocity", 0),
    spin: degrees(times("spin", 0)),
    scale: times("scale", 1),
    width: size.width / contentsScale,
    height: size.height / contentsScale,
    // The default color of a cell is opaque white.
    color: (given.color ?? [255, 255, 255, 255]).map((channel) => channel / 255),
  };
  for (const [name, [target, convert = (value) => value]] of Object.entries(NUMBERS))
    if (given[name]) cell[target] = convert(given[name]);
  for (const [suffix, target] of [["Range", "colorRange"], ["Speed", "colorSpeed"]]) {
    const channels = CHANNELS.map((channel) => given[channel + suffix] ?? 0);
    if (channels.some(Boolean)) cell[target] = channels;
  }
  return Object.values(cell).flat().every(isNumber) && cell.rate >= 0 && cell.lifetime >= 0 ? cell : undefined;
}

/** `{particles, unresolved}` for the properties of a `CAEmitterLayer`, or undefined. */
export function particles(given) {
  const unresolved = [];
  const [x, y] = given.emitterPosition ?? [0, 0];
  const shape = SHAPES[given.emitterShape ?? "point"]?.(given.emitterSize ?? [0, 0]);
  if (!shape || !isNumber(x) || !isNumber(y)) return;
  const live = (given.emitterCells ?? []).filter((cell) => cell.isEnabled !== false && cell.enabled !== false);
  const cells = live.map((cell) => cellOf(cell.arguments ?? cell, given, unresolved));
  if (cells.includes(undefined)) return;
  if (["cuboid", "sphere"].includes(given.emitterShape)) unresolved.push("emitterShape");
  if (given.emitterMode === "points") unresolved.push("emitterMode");
  if (!["unordered", "oldestFirst", undefined].includes(given.renderMode)) unresolved.push("renderMode");
  for (const name of Object.keys(given)) if (!LAYER.has(name)) unresolved.push(name);
  const outline = given.emitterMode === "outline" ? { outline: true } : {};
  return { particles: { x, y, ...shape, ...outline, seed: given.seed ?? 0, cells }, unresolved: [...new Set(unresolved)] };
}
