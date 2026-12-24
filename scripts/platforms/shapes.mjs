// Marks drawn from plain geometry: a check is two stroked segments, a chevron two, a
// magnifier a circle and a line, all with round caps. Each shape fills the box of the mark
// that a reference host measured (`x`, `y`, `width`, `height` in points), meets the vertices
// it measured (`leftY`, `rightY`, `topX`, `bottomX`: where the outermost columns and rows are
// covered most) and has the stroke whose painted area equals the measured `area`. No symbol
// of a platform is copied or traced; the result is a glyph of a control table.

const round = (value) => Math.round(value * 100) / 100;
const distance = ([ax, ay], [bx, by]) => Math.hypot(bx - ax, by - ay);

/// The stroke whose round-capped path covers `area`: area = stroke × length + π stroke² / 4,
/// where the length itself depends on the stroke through `path`.
function strokeFor(area, path) {
  let stroke = 1;
  for (let step = 0; step < 32; step += 1) {
    const { length } = path(stroke);
    stroke = (area - (Math.PI * stroke * stroke) / 4) / length;
  }
  if (!(stroke > 0)) throw new Error(`no stroke covers ${area}`);
  return stroke;
}

const glyph = (mark, d, stroke, source) => ({
  viewBox: `0 0 ${mark.width} ${mark.height}`,
  d,
  source,
  stroke: round(stroke),
});

/// A polyline through points that `vertices(stroke)` gives in the mark's box.
function polyline(mark, vertices, source) {
  const path = (stroke) => {
    const points = vertices(stroke);
    const length = points.slice(1).reduce((sum, point, at) => sum + distance(points[at], point), 0);
    return { points, length };
  };
  const stroke = strokeFor(mark.area, path);
  const [first, ...rest] = path(stroke).points.map(([x, y]) => `${round(x)} ${round(y)}`);
  return glyph(mark, `M${first}${rest.map((point) => `L${point}`).join("")}`, stroke, source);
}

/// A chevron; its tip is where the host measured the middle of the side it points to.
export function chevron(mark, direction, source) {
  if (direction === "right" || direction === "left") return sideChevron(mark, direction, source);
  const tip = (direction === "down" ? mark.bottomX : mark.topX) - mark.x;
  return polyline(
    mark,
    (stroke) => {
      const [base, apex] = direction === "down" ? [stroke / 2, mark.height - stroke / 2] : [mark.height - stroke / 2, stroke / 2];
      return [
        [stroke / 2, base],
        [tip, apex],
        [mark.width - stroke / 2, base],
      ];
    },
    source,
  );
}

/// A chevron that points `left` or `right`; its tip is at the measured left or right middle.
export function sideChevron(mark, direction, source) {
  const tip = (direction === "right" ? mark.rightY : mark.leftY) - mark.y;
  return polyline(
    mark,
    (stroke) => {
      const [base, apex] = direction === "right" ? [stroke / 2, mark.width - stroke / 2] : [mark.width - stroke / 2, stroke / 2];
      return [
        [base, stroke / 2],
        [apex, tip],
        [base, mark.height - stroke / 2],
      ];
    },
    source,
  );
}

/// A check: down from the left end to the lowest point, then up to the right end.
export function check(mark, source) {
  return polyline(
    mark,
    (stroke) => [
      [stroke / 2, mark.leftY - mark.y],
      [mark.bottomX - mark.x, mark.height - stroke / 2],
      [mark.width - stroke / 2, mark.rightY - mark.y],
    ],
    source,
  );
}

/// A magnifier: a ring whose middle is at the measured top middle and left middle, and a
/// handle from the ring towards the bottom right corner of the box. A handle `thicker` than the
/// ring, by its share of the ring's line, is two lines side by side.
export function magnifier(mark, source, thicker = 0) {
  const [cx, cy] = [mark.topX - mark.x, mark.leftY - mark.y];
  const shape = (stroke) => {
    const radius = cx - stroke / 2;
    const inset = ((1 + thicker) * stroke) / 2;
    const end = [mark.width - inset, mark.height - inset];
    const angle = Math.atan2(end[1] - cy, end[0] - cx);
    const start = [cx + radius * Math.cos(angle), cy + radius * Math.sin(angle)];
    return { radius, start, end, length: 2 * Math.PI * radius + (1 + thicker) * distance(start, end) };
  };
  const stroke = strokeFor(mark.area, shape);
  const { radius, start, end } = shape(stroke);
  const r = round(radius);
  const top = `${round(cx)} ${round(cy - radius)}`;
  const bottom = `${round(cx)} ${round(cy + radius)}`;
  const along = distance(start, end);
  const beside = (side) => [start, end].map(([x, y]) => `${round(x - (side * (end[1] - start[1])) / along)} ${round(y + (side * (end[0] - start[0])) / along)}`).join("L");
  const apart = (thicker * stroke) / 2;
  const handle = (apart ? [-apart, apart] : [0]).map((side) => `M${beside(side)}`).join("");
  const d = `M${top}A${r} ${r} 0 1 1 ${bottom}A${r} ${r} 0 1 1 ${top}Z${handle}`;
  return glyph(mark, d, stroke, source);
}

/// A minus: one stroke across the middle of the box.
export function minus(mark, source) {
  const middle = mark.height / 2;
  return polyline(
    mark,
    (stroke) => [
      [stroke / 2, middle],
      [mark.width - stroke / 2, middle],
    ],
    source,
  );
}

/// A plus: a stroke across and a stroke down the middle of the box. The two overlap in a
/// square of the stroke and add a second pair of round caps, which the length that
/// `strokeFor` reads makes up for.
export function plus(mark, source) {
  const [cx, cy] = [mark.width / 2, mark.height / 2];
  const shape = (stroke) => ({
    length: mark.width + mark.height - 2 * stroke + (Math.PI * stroke) / 4 - stroke,
  });
  const stroke = strokeFor(mark.area, shape);
  const across = `M${round(stroke / 2)} ${round(cy)}L${round(mark.width - stroke / 2)} ${round(cy)}`;
  const down = `M${round(cx)} ${round(stroke / 2)}L${round(cx)} ${round(mark.height - stroke / 2)}`;
  return glyph(mark, across + down, stroke, source);
}

/// A cross: the two diagonals of the box. As in `plus`, the strokes overlap in a square of
/// the stroke and add a second pair of round caps.
export function cross(mark, source) {
  const shape = (stroke) => ({
    length: 2 * Math.hypot(mark.width - stroke, mark.height - stroke) + (Math.PI * stroke) / 4 - stroke,
  });
  const stroke = strokeFor(mark.area, shape);
  const [near, right, bottom] = [stroke / 2, mark.width - stroke / 2, mark.height - stroke / 2].map(round);
  return glyph(mark, `M${near} ${near}L${right} ${bottom}M${right} ${near}L${near} ${bottom}`, stroke, source);
}

/// Two arrows away from the middle, to the upper left and the lower right corner of the box: each has
/// a shaft that ends at 41.5 of 100 of the diagonal and arms along the sides of the box.
export function apartArrows(mark, stroke, source) {
  const edge = stroke / 2;
  const [arm, inner] = [mark.width * 0.337, mark.width * 0.415];
  const arrow = (corner, way) => {
    const at = (step) => round(corner + way * step);
    return `M${at(arm)} ${at(0)}H${at(0)}V${at(arm)}M${at(0)} ${at(0)}L${at(inner - edge)} ${at(inner - edge)}`;
  };
  return glyph(mark, `${arrow(edge, 1)}${arrow(mark.width - edge, -1)}`, stroke, source);
}

/// A question mark: a half ellipse over the top from the left end to the right, a curve that
/// leaves it downward and enters the stem downward, the stem, and a round dot. The ellipse meets
/// the measured top middle (`topX`) and left middle (`leftY`); the stem and the dot stand at the
/// bottom middle (`bottomX`) and span the runs of ink measured down the middle (`runs`: the
/// hook's top, the stem, the dot, from the frame's top).
export function question(mark, runs, source) {
  const [, stemRun, dotRun] = runs.map((run) => ({ start: run.start - mark.y, end: run.end - mark.y }));
  const [cx, cy, stemX] = [mark.topX - mark.x, mark.leftY - mark.y, mark.bottomX - mark.x];
  const wide = dotRun.end - dotRun.start;
  const dotY = (dotRun.start + dotRun.end) / 2;
  const shape = (stroke) => {
    const rx = cx - stroke / 2;
    const ry = Math.max(0, cy - stroke / 2);
    const right = [cx + rx, cy];
    const bend = [stemX, Math.max(cy, (stemRun.start + stemRun.end) / 2)];
    const end = [stemX, stemRun.end - stroke / 2];
    // Both ends of the curve run downward: it is a little longer than the straight line.
    const curve = distance(right, bend) * 1.1;
    const arc = Math.PI * Math.sqrt((rx * rx + ry * ry) / 2);
    const length = arc + curve + distance(bend, end) + (Math.PI * wide * wide) / 4 / stroke;
    return { rx, ry, right, bend, end, length };
  };
  const stroke = strokeFor(mark.area, shape);
  const { rx, ry, right, bend, end } = shape(stroke);
  const point = ([x, y]) => `${round(x)} ${round(y)}`;
  const middle = (right[1] + bend[1]) / 2;
  const [ring, r] = [round(stemX - (wide - stroke) / 2), round((wide - stroke) / 2)];
  const d =
    `M${point([cx - rx, cy])}A${round(rx)} ${round(ry)} 0 0 1 ${point(right)}` +
    `C${point([right[0], middle])} ${point([stemX, middle])} ${point(bend)}L${point(end)}` +
    `M${ring} ${round(dotY)}A${r} ${r} 0 1 1 ${round(ring + 2 * r)} ${round(dotY)}A${r} ${r} 0 1 1 ${ring} ${round(dotY)}`;
  return glyph(mark, d, stroke, source);
}

/// A filled triangle that points `left` or `right`, over the whole of its box.
export function triangle(mark, direction, source) {
  const [width, height] = [round(mark.width), round(mark.height)];
  const [tip, base] = direction === "left" ? [0, width] : [width, 0];
  return { viewBox: `0 0 ${width} ${height}`, d: `M${tip} ${round(height / 2)}L${base} 0L${base} ${height}Z`, source };
}

/// The arrow of a speech bubble on one side of it, with its base on the bubble: two slopes of 45
/// degrees that leave the bubble in a curve and meet in a round tip. Where width and height leave a
/// sum of both radii, the measured area tells them apart.
export function bubbleArrow(mark, side, source) {
  const upright = side === "top" || side === "bottom";
  const [half, height] = upright ? [mark.width / 2, mark.height] : [mark.height / 2, mark.width];
  const [run, rise] = [Math.SQRT1_2, 1 - Math.SQRT1_2];
  const both = (half - height) / (run - rise);
  const slope = half - run * both;
  const covered = (tip) => (height + (Math.SQRT2 - 1) * tip) ** 2 - tip ** 2 * (1 - Math.PI / 4) + 2 * (both - tip) ** 2 * (Math.SQRT2 - 1 - Math.PI / 8);
  let [low, high] = [0, both];
  for (let step = 0; step < 40; step += 1) {
    const middle = (low + high) / 2;
    if (covered(middle) < mark.area) low = middle;
    else high = middle;
  }
  const [tip, foot] = [low, both - low];
  // Along the side and away from the bubble, from one end of the base to the other.
  const points = [[0, 0], [run * foot, rise * foot], [run * foot + slope, rise * foot + slope], [half + run * tip, height - rise * tip], [2 * half - run * foot, rise * foot], [2 * half, 0]];
  const place = ([along, away]) => ({ bottom: [along, away], top: [along, height - away], right: [away, along], left: [height - away, along] })[side].map(round).join(" ");
  const turn = side === "bottom" || side === "left" ? [1, 0] : [0, 1];
  const [a, b, c, d, e, f] = points.map(place);
  const arc = (radius, way) => `A${round(radius)} ${round(radius)} 0 0 ${way}`;
  return { viewBox: `0 0 ${round(mark.width)} ${round(mark.height)}`, d: `M${a}${arc(foot, turn[0])} ${b}L${c}${arc(tip, turn[1])} ${d}L${e}${arc(foot, turn[0])} ${f}Z`, source };
}

/// A filled circle over the whole of its box.
export function disc(mark, source) {
  const [side, radius] = [round(mark.width), round(mark.width / 2)];
  const arc = `A${radius} ${radius} 0 1 1`;
  return { viewBox: `0 0 ${side} ${side}`, d: `M0 ${radius}${arc} ${side} ${radius}${arc} 0 ${radius}Z`, source };
}

/// A circle over the whole width of its box, whose line covers the measured area: π · line · (width − line).
export function ring(mark, source) {
  const line = (mark.width - Math.sqrt(mark.width * mark.width - (4 * mark.area) / Math.PI)) / 2;
  const radius = round((mark.width - line) / 2);
  const [left, middle, arc] = [round(line / 2), round(mark.height / 2), `a${radius} ${radius} 0 1 1`];
  return glyph(mark, `M${left} ${middle}${arc} ${round(2 * radius)} 0${arc} ${round(-2 * radius)} 0`, line, source);
}

/// Two chevrons that point away from each other, up and down, each over 36 of 100 of the height.
export function chevronsApart(mark, source) {
  const rise = mark.height * 0.36;
  const shape = (stroke) => {
    const [near, middle, far] = [stroke / 2, mark.width / 2, mark.width - stroke / 2];
    const [tip, foot] = [stroke / 2, rise - stroke / 2];
    const up = [[near, foot], [middle, tip], [far, foot]];
    return { lines: [up, up.map(([x, y]) => [x, mark.height - y])], length: 4 * distance(up[0], up[1]) + (Math.PI * stroke) / 4 };
  };
  const stroke = strokeFor(mark.area, shape);
  const line = (points) => `M${points.map((point) => point.map(round).join(" ")).join("L")}`;
  return glyph(mark, shape(stroke).lines.map(line).join(""), stroke, source);
}

/// The letter i in a circle, over the whole of its box: its stem is as wide as the line of the circle.
export function circledI(mark, source) {
  const line = mark.height * 0.077;
  const [middle, radius] = [mark.height / 2, (mark.height - line) / 2];
  const at = (share) => round(mark.height * share);
  const circle = `M${round(middle - radius)} ${round(middle)}a${round(radius)} ${round(radius)} 0 1 1 ${round(2 * radius)} 0a${round(radius)} ${round(radius)} 0 1 1 ${round(-2 * radius)} 0`;
  return glyph(mark, `${circle}M${at(0.5)} ${at(0.27)}h0.01M${at(0.43)} ${at(0.44)}H${at(0.52)}V${at(0.71)}M${at(0.41)} ${at(0.71)}H${at(0.62)}`, line, source);
}

/// A regular five-pointed star of the measured area, with its feet on the lower edge of a square
/// place of `side` that it stands in the middle of. An outer radius r covers 1.1226 r².
export function star(mark, side, source) {
  const outer = Math.sqrt(mark.area / 1.1226);
  const inner = outer * (Math.sin(Math.PI / 10) / Math.sin((7 * Math.PI) / 10));
  const middle = side - outer * Math.cos(Math.PI / 5);
  const points = Array.from({ length: 10 }, (_, at) => {
    const [turn, radius] = [(at * Math.PI) / 5, at % 2 ? inner : outer];
    return `${round(side / 2 + radius * Math.sin(turn))} ${round(middle - radius * Math.cos(turn))}`;
  });
  return { viewBox: `0 0 ${side} ${side}`, d: `M${points.join("L")}Z`, source };
}
