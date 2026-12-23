// Also embedded as a standalone function in render-page's classic script.
type Json = Record<string, any>;

/// A gradient of a model drawing for a canvas whose colors are mixed in `space`. Canvas 2D
/// mixes the stops in the canvas's own space and pads the ends, so a gradient mixed in
/// another space is written with more stops, and one that repeats, reflects or stops at its
/// ends is written out over every period the bitmap reaches.
export function drawingGradient(
  ctx: CanvasRenderingContext2D,
  data: Json,
  space: string,
): CanvasGradient {
  const encoded = (v: number) => (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);
  const decoded = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  const mixedIn = data.colorSpace ?? "srgb";
  // Colors are mixed without their alpha multiplied in, as Canvas 2D mixes them.
  const between = (from: Json, to: Json): Json[] => {
    const STEPS = 48;
    const parts = [from, to].map((stop) =>
      [1, 3, 5, 7].map((at) => parseInt(stop.color.slice(at, at + 2), 16) / 255),
    );
    const read = mixedIn === "srgb-linear" ? decoded : (v: number) => v;
    const write = mixedIn === "srgb-linear" ? encoded : (v: number) => v;
    return Array.from({ length: STEPS - 1 }, (_, index) => {
      const t = (index + 1) / STEPS;
      const mix = (channel: number) => {
        const [a, b] = parts.map((part) => part[channel]!) as [number, number];
        return channel === 3 ? a + (b - a) * t : write(read(a) + (read(b) - read(a)) * t);
      };
      return {
        offset: from.offset + (to.offset - from.offset) * t,
        color: `color(srgb ${mix(0)} ${mix(1)} ${mix(2)} / ${mix(3)})`,
      };
    });
  };
  const given = (data.stops ?? []) as Json[];
  const stops =
    mixedIn === space
      ? given
      : given.flatMap((stop, index) => {
          const next = given[index + 1];
          return next && next.offset > stop.offset ? [stop, ...between(stop, next)] : [stop];
        });
  if (data.kind === "conicGradient") {
    const gradient = ctx.createConicGradient(data.angle, data.x, data.y);
    for (const stop of stops) gradient.addColorStop(stop.offset, stop.color);
    return gradient;
  }
  const linear = data.kind === "linearGradient";
  const over = (from: number, to: number): CanvasGradient => {
    const at = (t: number) =>
      [data.x0 + t * (data.x1 - data.x0), data.y0 + t * (data.y1 - data.y0)] as const;
    if (linear) return ctx.createLinearGradient(...at(from), ...at(to));
    const radius = (t: number) => data.r0 + t * (data.r1 - data.r0);
    return ctx.createRadialGradient(...at(from), radius(from), ...at(to), radius(to));
  };
  const spread = data.spread ?? "pad";
  if (spread === "pad") {
    const gradient = over(0, 1);
    for (const stop of stops) gradient.addColorStop(stop.offset, stop.color);
    return gradient;
  }
  const once: Json[] = [
    { offset: 0, color: stops[0]!.color },
    ...stops,
    { offset: 1, color: stops[stops.length - 1]!.color },
  ];
  if (spread === "decal") {
    const gradient = over(0, 1);
    const nothing = "rgba(0, 0, 0, 0)";
    gradient.addColorStop(0, nothing);
    for (const stop of once) gradient.addColorStop(stop.offset, stop.color);
    gradient.addColorStop(1, nothing);
    return gradient;
  }
  const inverse = ctx.getTransform().inverse();
  const { width, height } = ctx.canvas;
  const corners = [
    [0, 0],
    [width, 0],
    [0, height],
    [width, height],
  ].map(([x, y]) => inverse.transformPoint({ x: x!, y: y! }));
  const [dx, dy] = [data.x1 - data.x0, data.y1 - data.y0];
  let [from, to] = [0, 1];
  if (linear) {
    const along = corners.map(
      (p) => ((p.x - data.x0) * dx + (p.y - data.y0) * dy) / (dx * dx + dy * dy),
    );
    [from, to] = [Math.floor(Math.min(...along)), Math.ceil(Math.max(...along))];
  } else {
    if (data.r0 !== 0) throw new Error("a repeated radial gradient needs a start radius of 0");
    // On the cone from a point, a point at distance d from it lies at most at
    // d / (r1 - |focal offset|).
    const reach = data.r1 - Math.hypot(dx, dy);
    if (reach <= 0) throw new Error("the start point is not inside the end circle");
    to = Math.ceil(
      Math.max(...corners.map((p) => Math.hypot(p.x - data.x0, p.y - data.y0))) / reach,
    );
  }
  to = Math.max(to, from + 1);
  if (to - from > 4096) throw new Error("too many periods");
  const gradient = over(from, to);
  for (let period = from; period < to; period += 1) {
    const backwards = spread === "reflect" && Math.abs(period % 2) === 1;
    const run = backwards
      ? once.map((stop): Json => ({ ...stop, offset: 1 - stop.offset })).reverse()
      : once;
    for (const stop of run)
      gradient.addColorStop((period - from + stop.offset) / (to - from), stop.color);
  }
  return gradient;
}
