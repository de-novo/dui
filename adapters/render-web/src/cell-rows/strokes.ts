// Strokes CSS has no property for, each drawn as the plain geometry it means on a scene
// whose outline the row knows:
// - a trimmed outline (Core Animation `strokeStart` and `strokeEnd`, Android `trimPath*`)
//   is the part of the polyline between the two fractions of its length, moved by the
//   offset;
// - a stroke on one side of a box (SVG Strokes `stroke-alignment`) is a centred stroke on
//   the box grown or shrunk by half the stroke width;
// - a wavy stroke on a straight line is a sine of the amplitude and wavelength along it,
//   drawn as a sine of unit size scaled by the two lengths, which the browser resolves in
//   any unit (CSS Values 4 typed arithmetic), with a stroke width the scale leaves alone.
import type { Json } from "../cells.js";
import type { SceneNode } from "../fixturelib.js";
import {
  cssValue,
  el,
  row,
  smallLength,
  stage,
  target,
  type CellRow,
  type ReferenceCss,
  type Style,
} from "./kit.js";

/** An SVG canvas of the whole 160x100 page in user units of a pixel. */
const canvas = (child: SceneNode) => () =>
  stage([
    el("svg", { display: "block", width: "160px", height: "100px" }, [child], {
      viewBox: "0 0 160 100",
    }),
  ]);
const line = { fillPaint: "none", strokePaint: "#2050c0" };

type Point = [x: number, y: number];
/** The trimmed outline: down the left side, then along the top. */
const ELBOW: Point[] = [
  [20, 80],
  [20, 20],
  [140, 20],
];
const pathData = (points: Point[]) =>
  points.map(([x, y], index) => `${index ? "L" : "M"}${x} ${y}`).join(" ");

const fraction = (value: Json | undefined, absent: number) =>
  value === undefined ? absent : value.kind === "number" ? Number(value.value) : Number.NaN;

/** The part of a polyline between two distances along it. */
function polylinePart(points: Point[], from: number, to: number): Point[] {
  const out: Point[] = [];
  let walked = 0;
  for (let index = 1; index < points.length; index += 1) {
    const [x0, y0] = points[index - 1];
    const [x1, y1] = points[index];
    const length = Math.hypot(x1 - x0, y1 - y0);
    const at = (distance: number): Point => {
      const share = (distance - walked) / length;
      return [x0 + (x1 - x0) * share, y0 + (y1 - y0) * share];
    };
    if (to >= walked && from <= walked + length) {
      if (!out.length) out.push(at(Math.max(from, walked)));
      out.push(at(Math.min(to, walked + length)));
    }
    walked += length;
  }
  return out;
}

/** The elbow's `d`: its part between the trim fractions, moved by the offset. */
const trimCss: ReferenceCss = (_input, _view, values, tag) => {
  if (tag !== "path") return [];
  const offset = fraction(values.pathTrimOffset, 0);
  const start = fraction(values.pathTrimStart, 0) + offset;
  const end = fraction(values.pathTrimEnd, 1) + offset;
  if (![start, end].every(Number.isFinite) || start < 0 || end > 1) return [];
  if (end <= start) return ["stroke: none"];
  const total = ELBOW.slice(1).reduce(
    (sum, [x, y], index) => sum + Math.hypot(x - ELBOW[index][0], y - ELBOW[index][1]),
    0,
  );
  return [`d: path("${pathData(polylinePart(ELBOW, start * total, end * total))}")`];
};

/** A rectangle as a path, clockwise from its top left corner. */
const boxPath = (x: number, y: number, width: number, height: number) =>
  `M${x} ${y} H${x + width} V${y + height} H${x} Z`;

/**
 * The box's outline grown or shrunk by half the stroke width `width` per side; its mitred
 * corners stay square. The box's edges lie on whole pixels, where a clip, a mask and a
 * stroke edge cover pixels alike: on a curve Chrome antialiases a clip or mask edge unlike
 * a stroke edge, by up to 46 of 255 levels.
 */
const alignCss =
  (box: [x: number, y: number, width: number, height: number], width: number): ReferenceCss =>
  (_input, _view, values, tag) => {
    const side = values.strokeAlignment;
    if (tag !== "path" || side?.kind !== "number") return [];
    const grow = (Number(side.value) * width) / 2;
    const [x, y, w, h] = box;
    return [`d: path("${boxPath(x - grow, y - grow, w + 2 * grow, h + 2 * grow)}")`];
  };

/**
 * A sine of unit amplitude and period, `periods` long, as straight segments of 1/96 of a
 * period: the wavy stroke's meaning on every platform is a polyline of the sine at that
 * resolution, whose chords stay within 0.0005 amplitudes of it. Chrome strokes a polyline
 * by its points, so the points are the ones the meaning gives, and Chrome would flatten a
 * curve after the scale by up to a tenth of a pixel.
 */
function unitSine(periods: number): string {
  const steps = 96;
  const fixed = (value: number) => String(Number(value.toFixed(6))).replace(/^(-?)0\./, "$1.");
  const points: string[] = [];
  for (let index = 0; index <= periods * steps; index += 1) {
    const u = index / steps;
    points.push(`${fixed(u)} ${fixed(Math.sin(2 * Math.PI * u))}`);
  }
  return `M${points.join("L")}`;
}

/** The wavy line's start on the canvas. */
const WAVE_START: Point = [-10, 50];

/**
 * The wavy line as the unit sine scaled by the amplitude and wavelength. `periods` of it
 * reach past the canvas edge at the row's shortest wavelength, so that the line's ends,
 * which differ, stay out of sight.
 */
const waveCss = (periods: number): ReferenceCss => {
  const wave = unitSine(periods);
  return (_input, view, values, tag) => {
    if (tag !== "path") return [];
    const amplitude = values.strokeWaveAmplitude;
    const wavelength = values.strokeWaveLength;
    const a = amplitude && cssValue(amplitude, view);
    const l = wavelength && cssValue(wavelength, view);
    if (!a || !l) return [];
    return [
      `d: path("${wave}")`,
      `transform: translate(${WAVE_START[0]}px, ${WAVE_START[1]}px) scale(calc(${l} / 1px), calc(${a} / 1px))`,
      "vector-effect: non-scaling-stroke",
    ];
  };
};

/**
 * Wavelengths of about 40 CSS pixels in every unit and both views, so that the unit sine
 * covers the line at the contrast of 0.6 times as long.
 */
function waveLength(unit: string): number {
  if (["px", "dp"].includes(unit)) return 40;
  if (["vw", "svw", "lvw", "dvw", "vmin", "cqw", "cqi", "cqmin"].includes(unit)) return 10;
  if (/^([sld]?v|cq)/.test(unit)) return 5;
  const amounts: Record<string, number> = {
    em: 2,
    rem: 2.5,
    ex: 4.5,
    ch: 4,
    cap: 3,
    ic: 2,
    lh: 1.7,
    rlh: 2.2,
    rex: 5.5,
    rch: 5,
    rcap: 3.5,
    ric: 2.5,
    pt: 30,
    sp: 27,
  };
  return amounts[unit] ?? 40;
}

const wavy = (style: Style) =>
  canvas(
    target(
      el("path", { ...line, strokeWidth: "3px", ...style }, [], {
        d: `M${WAVE_START[0]} ${WAVE_START[1]} L170 ${WAVE_START[1]}`,
      }),
    ),
  );

export function strokeRows(): Record<string, CellRow> {
  const elbow = (style: Style) =>
    canvas(
      target(el("path", { ...line, strokeWidth: "6px", ...style }, [], { d: pathData(ELBOW) })),
    );
  const trim = (spec: { value: number; contrast: number; scene: () => SceneNode }) =>
    row(
      { ...spec, numbers: [spec.value, spec.contrast], css: trimCss },
      "dash of the outline's trimmed part",
    );
  return {
    pathTrimStart: trim({ value: 0.2, contrast: 0, scene: elbow({}) }),
    pathTrimEnd: trim({ value: 0.8, contrast: 1, scene: elbow({}) }),
    pathTrimOffset: trim({
      value: 0.1,
      contrast: 0,
      scene: elbow({ pathTrimStart: 0.2, pathTrimEnd: 0.6 }),
    }),
    // A stroke outside a box, against one centred on it.
    strokeAlignment: row(
      {
        value: 1,
        contrast: 0,
        numbers: [1, 0],
        scene: canvas(
          target(el("path", { ...line, strokeWidth: "8px" }, [], { d: boxPath(40, 20, 80, 60) })),
        ),
        css: alignCss([40, 20, 80, 60], 8),
      },
      "stroke twice as wide, clipped or masked by the outline",
    ),
    strokeWaveAmplitude: row(
      {
        value: "6px",
        contrast: "12px",
        lengthAmount: smallLength,
        lengthContrast: (amount) => amount * 2,
        scene: wavy({ strokeWaveLength: "40px" }),
        css: waveCss(5),
      },
      "outline moved along its normal by a sine",
    ),
    strokeWaveLength: row(
      {
        value: "40px",
        contrast: "24px",
        lengthAmount: waveLength,
        lengthContrast: (amount) => amount * 0.6,
        scene: wavy({ strokeWaveAmplitude: "6px" }),
        css: waveCss(9),
      },
      "outline moved along its normal by a sine",
    ),
  };
}
