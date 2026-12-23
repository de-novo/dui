// Where the pictures of the panels of iOS are read, in points from the corner of each panel.
// `frame` is the panel on the screen, `window` a point of the page behind it, `points` give a
// color, `marks` and `words` the ink in a rect ([x, y, width, height]). `texts.fixed` are the words
// that iOS writes itself; everything else is what the case gives to the control.

/// The sheet of text formats stands 8 points from the sides and from the bottom of the screen.
const formats = (height) => ({ x: 8, y: 866 - height, width: 386, height });
const FORMAT = { kind: "text-format-panel", frame: formats(270), window: [1, 1] };
/// A glyph of the sheet: the rect around the middle of its button.
const around = (x, y, width = 32, height = 26) => [x - width / 2, y - height / 2, width, height];
const ROWS = [87.2, 143.8, 200.5];
/// How many places of a circle are read, clockwise from the top.
export const TURNS = 24;
/// Points on a circle, one for each of its places.
const circle = (name, [x, y], radius) => Object.fromEntries(Array.from({ length: TURNS }, (_, at) => {
  const angle = (at * 2 * Math.PI) / TURNS;
  return [`${name}.${at}`, [x + radius * Math.sin(angle), y - radius * Math.cos(angle)]];
}));
/// The light inside the edge of a sheet of glass: the three pixels of its first point.
const rim = (y, x = 0, name = "rim") => Object.fromEntries([0, 1, 2].map((at) => [`${name}.${at}`, [x + (at + 0.5) / 3, y]]));
const WELL = [346.632, 87.242];

/// The rows of a sheet that an application puts together, each of components in their sizes.
const rows = (...all) => all.map((row) => ({ kind: "text-format-row", slots: { content: row.map(([variant, size]) => ({ kind: "text-format-item", variant, size })) } }));

/// The sheet of a panel that takes the whole screen but its top.
const SHEET = { x: 0, y: 72, width: 402, height: 802 };
const COLORS = { kind: "color-picker", frame: SHEET, window: [200, -4], words: { title: [170, 16, 70, 24] } };
/// The button that closes a sheet, a circle of glass.
const CLOSE = { points: { close: [348, 38], ...rim(38, 342) }, marks: { cross: [350, 28, 24, 22] } };
const SHARE = { kind: "share-sheet", frame: { x: 9, y: 498, width: 384, height: 367 }, window: [200, -4] };
/// The colors in the grid of the color panel.
export const CELLS = { columns: 12, rows: 10 };
const cells = Object.fromEntries(Array.from({ length: CELLS.columns * CELLS.rows }, (_, at) => {
  const [row, column] = [Math.floor(at / CELLS.columns), at % CELLS.columns];
  return [`cell.${row}.${column}`, [16 + 31 * (column + 0.5), 102 + 30.83 * (row + 0.5)]];
}));

export const PANELS = {
  "color-picker": {
    ...COLORS,
    texts: { fixed: ["Colors", "Grid", "Spectrum", "Sliders", "OPACITY", "100%"] },
    points: {
      sheet: [201, 40], ways: [140, 60], way: [20, 71], ...cells, cellRing: [357, 117], square: [20, 457.5], field: [316, 467], line: [201, 507.17],
      ...Object.fromEntries([0, 1, 2, 3, 4].map((at) => [`offered.${at}`, [128 + 48 * at, 544]])), add: [358, 537],
    },
    marks: { cross: [362, 14, 26, 26], plus: [359.5, 536, 17, 17], pipette: [14, 12, 32, 32] },
    words: { ...COLORS.words, heading: [15, 426, 65, 18], share: [320, 450, 58, 34], grid: [60, 60, 34, 22], spectrum: [165, 60, 72, 22], sliders: [298, 60, 52, 22] },
  },
  "color-picker-chosen": { ...COLORS, given: { accentColor: "#ff401380" }, texts: { fixed: ["50%"] }, words: { share: [320, 450, 58, 34] } },
  "color-picker-opaque": { ...COLORS, given: { accentColor: "#008080" }, numbers: { opaque: 1 }, texts: { fixed: ["Colors"] } },
  "text-format-panel": {
    ...FORMAT,
    texts: { fixed: ["Format", "Default Font"] },
    points: { sheet: [200, 30], ...rim(135), group: [50, 105], close: [349, 18], ...circle("hue", WELL, 18), ...circle("pale", WELL, 14.5) },
    words: { title: [14, 18, 90, 30], font: [36, 130, 95, 28] },
    marks: {
      cross: [338, 24, 22, 22],
      bold: around(51, ROWS[0], 24), italic: around(125, ROWS[0], 24), underline: around(199, ROWS[0], 24), strike: around(272.5, ROWS[0], 24),
      open: [156, 130, 18, 28], smaller: around(226.5, ROWS[1], 24, 10), larger: around(282.5, ROWS[1], 24),
      pen: [335, 130, 24, 21.3], penLine: [335, 151.6, 24, 5],
      start: around(43, ROWS[2]), middle: around(100.7, ROWS[2]), end: around(158, ROWS[2]),
      // Each list: its marks, and its lines in a second color.
      discs: [216, 190, 6, 22], discLines: [223, 190, 17, 22],
      dashes: [273, 190, 6, 22], dashLines: [280, 190, 17, 22],
      numbers: [331, 190, 6, 22], numberLines: [337.5, 190, 17, 22],
    },
  },
  "text-format-panel-marked": {
    ...FORMAT,
    texts: { fixed: ["Format", "Default Font"] },
    numbers: { bold: 1, underline: 1, alignment: 1, list: 0 },
    given: { accentColor: "#ff0000" },
    points: { chosen: [30, 87], mark: [96.5, 87] },
    words: { title: [14, 18, 90, 30], font: [36, 130, 95, 28] },
    marks: { bold: around(51, ROWS[0], 24), discLines: [223, 190, 16, 22] },
  },
  "text-format-panel-styles": {
    ...FORMAT,
    // UIFont.boldSystemFont is the semibold font of iOS.
    frame: formats(214),
    texts: { fixed: ["Format"] },
    slots: {
      content: [
        { kind: "text-format-row", slots: { content: [{ kind: "text-format-style", numbers: { "font-size": 28, "font-weight": 600 }, label: "Title" }, { kind: "text-format-style", states: ["selected"], label: "Body" }] } },
        { kind: "text-format-row", slots: { content: [{ kind: "text-format-item", variant: "font-attributes", size: "small", numbers: { bold: 1, underline: 1 } }, { kind: "text-format-item", variant: "font-size", size: "small" }] } },
      ],
    },
    words: { title: [14, 18, 90, 30], heading: [36, 72, 60, 30], body: [116, 76, 46, 24] },
  },
  "text-format-panel-others": {
    ...FORMAT,
    texts: { fixed: ["Format"] },
    slots: { content: rows([["alignment-and-justification", "regular"], ["indentation", "small"]], [["line-height", "regular"], ["font-point-size", "small"]], [["highlight", "regular"], ["highlight-picker", "small"]]) },
    words: { title: [14, 18, 90, 30] },
    marks: {
      justified: around(197, ROWS[0]),
      lessLines: [256, 76, 16.6, 24], less: [273.6, 80, 10, 16], more: [324, 80, 9, 16], moreLines: [335, 76, 16, 24],
      spacing: [30, 130, 10, 28], spacingLines: [41, 130, 20, 28], up: [194, 130, 14, 14], down: [194, 144, 14, 12],
      dot: around(337.3, ROWS[2]),
    },
  },
  "font-picker": {
    kind: "font-picker",
    frame: SHEET,
    window: [200, -4],
    texts: { fixed: ["Choose Font", "Search", "A"] },
    points: { ...CLOSE.points, sheet: [10, 240], field: [200, 93], ...rim(93, 16, "field"), group: [30, 230], line: [200, 237.83] },
    marks: { ...CLOSE.marks, magnifier: [26, 82, 24, 24], microphone: [350, 80, 24, 28] },
    words: { title: [140, 26, 120, 26], search: [52, 82, 70, 24], letter: [30, 160, 24, 18] },
  },
  "dictionary-panel": {
    kind: "dictionary-panel",
    frame: { x: 0, y: 62, width: 402, height: 812 },
    window: [200, -4],
    slots: { title: ["apple"] },
    texts: { fixed: ["No Content Found", "Search Web", "Manage Dictionaries"] },
    points: { ...CLOSE.points, sheet: [40, 300] },
    marks: CLOSE.marks,
    words: { title: [170, 25, 64, 30], none: [100, 345, 200, 26], search: [140, 388, 130, 26], manage: [105, 434, 200, 28] },
  },
  "share-sheet": {
    ...SHARE,
    slots: { label: ["Hello"] },
    texts: { fixed: ["Copy", "More", "Save to Files"] },
    points: { sheet: [300, 60], ...rim(120), line: [200, 104.8], disc: [31, 292], discMiddle: [59, 287] },
    marks: { typed: [38, 36, 38, 40], more: [130, 140, 38, 28], pages: [45, 262, 30, 38], folder: [129, 264, 38, 31] },
    words: { label: [100, 44, 60, 26], more: [118, 195, 45, 16], copy: [40, 319, 40, 17], save: [108, 318, 90, 18] },
  },
  "share-sheet-link": {
    ...SHARE,
    variant: "link",
    slots: { title: ["Example Domain"], label: ["example.com"] },
    texts: { fixed: ["Copy", "More"] },
    marks: { compass: [38, 36, 38, 40], glasses: [122, 266, 52, 26] },
    words: { title: [100, 36, 140, 20.5], label: [100, 57, 120, 20], more: [118, 195, 45, 16], copy: [40, 319, 40, 17], read: [108, 318, 90, 34] },
  },
};
