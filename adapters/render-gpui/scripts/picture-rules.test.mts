import assert from "node:assert/strict";
import { test } from "node:test";

import { compareHeights, type Heights } from "./picture-heights.mts";
import { reportStrict, strictVerdict, type Verdict } from "./picture-rules.mts";
import { faintFill, largestSquare, solidDifference } from "./picture-solids.mts";
import type { Color, Frame, Picture } from "./pixels.mts";

interface Box extends Frame {
  color?: Color;
}

const WHITE = [255, 255, 255];
const BLACK = [0, 0, 0];
const GREY = [130, 130, 130];
const SIZE = { width: 60, height: 60 };

const isIn = (box: Frame, x: number, y: number) =>
  x >= box.x && x < box.x + box.width && y >= box.y && y < box.y + box.height;

/** The marks of a comparison in which these boxes differ. */
const marked = (...boxes: Box[]) =>
  Uint8Array.from({ length: SIZE.width * SIZE.height }, (_, at) =>
    boxes.some((box) => isIn(box, at % SIZE.width, Math.floor(at / SIZE.width))) ? 1 : 0,
  );

/** A white picture with boxes of ink on it. */
function picture(...boxes: Box[]): Picture {
  const pixels = Buffer.alloc(SIZE.width * SIZE.height * 3);
  for (let at = 0; at < SIZE.width * SIZE.height; at += 1)
    pixels.set(
      boxes.find((box) => isIn(box, at % SIZE.width, Math.floor(at / SIZE.width)))?.color ?? WHITE,
      at * 3,
    );
  return { ...SIZE, channels: 3, pixels };
}

const none = () => false;
const noHeights: Heights = { other: [], unchecked: [] };
const right = { solid: 0, heights: noHeights, lost: [], open: [] };

test("the largest square is found wherever it stands, also at the edges", () => {
  assert.deepEqual(
    largestSquare(
      marked({ x: 0, y: 0, width: 5, height: 9 }, { x: 53, y: 53, width: 7, height: 7 }),
      SIZE.width,
    ),
    { side: 7, x: 53, y: 53 },
  );
  assert.deepEqual(largestSquare(marked(), SIZE.width), undefined);
});

test("a long edge that stands a pixel further is no solid part, and an icon is one", () => {
  const line = { x: 2, y: 10, width: 50, height: 1 };
  assert.equal(solidDifference(marked(line), SIZE.width, 1, none), 1);
  assert.equal(
    solidDifference(marked(line, { x: 20, y: 30, width: 8, height: 10 }), SIZE.width, 2, none),
    4,
  );
});

test("what another rule judges is no solid part", () => {
  const text = { x: 20, y: 30, width: 12, height: 12 };
  assert.equal(
    solidDifference(marked(text), SIZE.width, 1, (x, y) => isIn(text, x, y)),
    0,
  );
});

const place = { x: 5, y: 10, width: 40, height: 12 };
const line = (y: number) => ({ node: "label", text: "word", x: 6, y, width: 30, height: 12 });
const glyphs = (y: number, color = BLACK) => ({ x: 8, y: y + 2, width: 12, height: 8, color });
const texts = [{ text: "word word", frame: place }];

test("a text that takes one line more or less than the host's has another height", () => {
  const twoLines = [{ text: "word word", frame: { ...place, height: 24 } }];
  assert.deepEqual(
    compareHeights(
      texts,
      [line(10), line(22)],
      [picture(glyphs(10), glyphs(22)), picture(glyphs(10))],
    ).other,
    [{ text: "word word", frame: place, ours: 20, host: 8 }],
  );
  assert.equal(
    compareHeights(twoLines, [line(10)], [picture(glyphs(10)), picture(glyphs(10), glyphs(22))])
      .other.length,
    1,
  );
  assert.deepEqual(compareHeights(texts, [line(11)], [picture(glyphs(11)), picture(glyphs(10))]), {
    other: [],
    unchecked: [],
  });
});

test("an edge that is half as strong as the text is no line of it", () => {
  const border = (color: Color) => ({ x: 0, y: 24, width: 60, height: 1, color });
  const field = [{ text: "word", frame: { x: 0, y: 5, width: 60, height: 22 } }];
  assert.deepEqual(
    compareHeights(
      field,
      [line(10)],
      [picture(glyphs(10), border([126, 126, 126])), picture(glyphs(10), border(GREY))],
    ).other,
    [],
  );
});

test("a line that runs out of its box over a ground like its letters is still one line", () => {
  const box = { x: 0, y: 5, width: 46, height: 34, color: BLACK };
  const long = [{ text: "word word", frame: { ...place, height: 24 } }];
  const [first, second] = [glyphs(10, WHITE), glyphs(22, WHITE)];
  assert.equal(
    compareHeights(
      long,
      [{ ...line(10), width: 52 }],
      [picture(first, box), picture(first, second, box)],
    ).other.length,
    1,
  );
});

test("a text whose height cannot be told is counted", () => {
  assert.equal(
    compareHeights(texts, [], [picture(glyphs(10)), picture(glyphs(10))]).unchecked.length,
    1,
  );
  assert.equal(
    compareHeights(texts, [line(10)], [picture(), picture(glyphs(10))]).unchecked.length,
    1,
  );
});

test("the rules make a verdict worse and never better", () => {
  const unknown = ["The look does not describe the variant sparkling"];
  const word = { text: "word", frame: place };
  const other: Heights = { other: [{ ...word, ours: 20, host: 8 }], unchecked: [] };
  const all: Verdict[] = ["equal", "near", "different"];
  assert.deepEqual(
    all.map((verdict) => strictVerdict(verdict, right)),
    ["equal", "near", "different"],
  );
  assert.deepEqual(
    all.map((verdict) => strictVerdict(verdict, { ...right, open: unknown })),
    ["limited", "limited", "different"],
  );
  assert.equal(strictVerdict("near", { ...right, solid: 4 }), "different");
  assert.equal(strictVerdict("near", { ...right, solid: 3.5 }), "near");
  assert.equal(strictVerdict("equal", { ...right, heights: other }), "different");
  assert.equal(strictVerdict("near", { ...right, lost: [word] }), "different");
  assert.equal(
    strictVerdict("equal", {
      ...right,
      open: ["The look does not describe the size medium", "The focus ring"],
    }),
    "equal",
  );
});

const part = { x: 10, y: 10, width: 12, height: 10 };
const filled = (color: Color) => picture({ ...part, color });

test("a fill that is a little off to one side is a fault from ten steps on, and near at best", () => {
  const [host, off, slight] = [
    filled([200, 200, 200]),
    filled([200, 189, 200]),
    filled([192, 200, 200]),
  ];
  assert.deepEqual(faintFill(off, host, 2, none), { side: 5, x: 5, y: 5, over: 9, isFault: true });
  assert.deepEqual(faintFill(slight, host, 2, none), {
    side: 5,
    x: 5,
    y: 5,
    over: 6,
    isFault: false,
  });
  assert.equal(faintFill(filled([195, 200, 200]), host, 2, none), undefined);
  assert.equal(faintFill(off, host, 3, none), undefined);
  assert.equal(
    faintFill(off, host, 2, () => true),
    undefined,
  );
  assert.deepEqual(
    [off, slight].map((ours) =>
      strictVerdict("equal", { ...right, faintFill: faintFill(ours, host, 2, none) }),
    ),
    ["near", "equal"],
  );
});

test("the report names what the rules found and counts it", () => {
  const row = {
    id: "field",
    scene: "light",
    ...right,
    faintFill: { side: 5, x: 1, y: 2, over: 9, isFault: true },
    lost: [{ text: "Name", frame: place }],
    open: ["The look does not describe the size mini"],
  };
  assert.deepEqual(reportStrict([row], "appkit"), [
    'appkit field (light) "Name": not found near its place',
    "appkit field (light) faint fill: a square of 5 pt at 1,2 is over 9 steps off",
    "1 texts not found near their places, 0 with another number of lines, 0 solid parts that differ",
    "1 faint fills, 0 more by few steps, which change no verdict",
    "1 pictures of a size that the look does not describe",
  ]);
});
