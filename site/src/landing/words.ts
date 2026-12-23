// The words behind the smoke. "did u see it?" is drawn letter by letter; the marked d, u and i
// stay on screen and gather into the product name while the other letters fade.
import { ease, ramp, type Range } from "./timeline.ts";

const NAME = "dui";

interface Layout {
  lines: string[];
  /** The letters of NAME in order, as [line, character]. */
  keep: [line: number, character: number][];
}

/** The layout that allows the larger letters wins. */
const LAYOUTS: Layout[] = [
  {
    lines: ["did u", "see it?"],
    keep: [
      [0, 0],
      [0, 4],
      [1, 4],
    ],
  },
  {
    lines: ["did", "u", "see", "it?"],
    keep: [
      [0, 0],
      [1, 0],
      [3, 0],
    ],
  },
];

/** Shares of the free area that the words may fill. */
const QUESTION_FILL = 0.9;
const NAME_FILL = 0.68;
/** Shares of the font size. */
const CAP_HEIGHT = 0.72;
const LINE_HEIGHT = 0.88;
const TRACKING = -0.05;

// Parts of the gathering motion. Letters travel sideways first, so the i passes below the u.
const FADE: Range = [0, 0.4];
const TRAVEL_X: Range = [0.2, 0.7];
const TRAVEL_Y: Range = [0.5, 1];

/** Free space between the header and the copy, in canvas pixels. */
export interface Area {
  left: number;
  top: number;
  width: number;
  height: number;
}

interface Place {
  size: number;
  x: number;
  y: number;
}

interface Letter {
  character: string;
  from: Place;
  /** Set for the letters that become part of the name. */
  to: Place | undefined;
}

const blockHeight = (lines: number) => CAP_HEIGHT + LINE_HEIGHT * (lines - 1);

export function createWords(colors: { ground: string; ink: string }) {
  const canvas = document.createElement("canvas");
  const context = canvas.getContext("2d")!;
  let letters: Letter[] = [];
  let drawn: number | undefined;

  function setSize(size: number) {
    context.font = `560 ${size}px "Wanted Sans", sans-serif`;
    context.letterSpacing = `${size * TRACKING}px`;
  }

  function measure(text: string) {
    const box = context.measureText(text);
    return {
      advance: box.width,
      left: box.actualBoundingBoxLeft,
      width: box.actualBoundingBoxLeft + box.actualBoundingBoxRight,
    };
  }

  /** Largest size at which the lines fit the width and the given share of the height. */
  function fit(lines: string[], area: Area, fill: number) {
    setSize(1000);
    const widest = Math.max(...lines.map((line) => measure(line).width));
    return Math.min((1000 * area.width) / widest, (area.height * fill) / blockHeight(lines.length));
  }

  function firstBaseline(area: Area, size: number, lines: number) {
    const top = area.top + (area.height - size * blockHeight(lines)) / 2;
    return top + size * CAP_HEIGHT;
  }

  function placeName(area: Area): Place[] {
    const size = fit([NAME], area, NAME_FILL);
    setSize(size);
    const box = measure(NAME);
    const x = area.left + (area.width - box.width) / 2 + box.left;
    const y = firstBaseline(area, size, 1);
    return [...NAME].map((_, index) => ({
      size,
      x: x + measure(NAME.slice(0, index)).advance,
      y,
    }));
  }

  function placeQuestion(area: Area, name: Place[]): Letter[] {
    const [best] = LAYOUTS.map((layout) => ({
      ...layout,
      size: fit(layout.lines, area, QUESTION_FILL),
    })).toSorted((a, b) => b.size - a.size);
    const { lines, keep, size } = best!;
    const baseline = firstBaseline(area, size, lines.length);
    setSize(size);
    return lines.flatMap((line, row) => {
      const start = area.left + measure(line).left;
      return [...line].map((character, column) => ({
        character,
        from: {
          size,
          x: start + measure(line.slice(0, column)).advance,
          y: baseline + row * size * LINE_HEIGHT,
        },
        to: name[keep.findIndex(([r, c]) => r === row && c === column)],
      }));
    });
  }

  function resize(width: number, height: number, area: Area) {
    canvas.width = width;
    canvas.height = height;
    letters = placeQuestion(area, placeName(area));
    drawn = undefined;
  }

  /** Draw the words at `gathered` (0 question, 1 name). Returns false when nothing changed. */
  function draw(gathered: number) {
    if (gathered === drawn) return false;
    drawn = gathered;
    const fade = 1 - ease(ramp(gathered, FADE));
    const across = ease(ramp(gathered, TRAVEL_X));
    const down = ease(ramp(gathered, TRAVEL_Y));
    context.globalAlpha = 1;
    context.fillStyle = colors.ground;
    context.fillRect(0, 0, canvas.width, canvas.height);
    context.fillStyle = colors.ink;
    for (const { character, from, to } of letters) {
      const end = to ?? from;
      context.globalAlpha = to ? 1 : fade;
      setSize(from.size + (end.size - from.size) * down);
      context.fillText(
        character,
        from.x + (end.x - from.x) * across,
        from.y + (end.y - from.y) * down,
      );
    }
    return true;
  }

  return { canvas, resize, draw };
}
