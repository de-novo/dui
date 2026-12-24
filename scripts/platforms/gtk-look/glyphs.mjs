// The marks of the controls as plain geometry: lines, arcs and boxes at the ends and the stroke
// that the marks in the pictures of the GTK host have. No icon of the theme is copied.
import { appsGlyph } from "./apps-glyph.mjs";
import { GESTURE_GLYPHS } from "./gestures.mjs";

const box = (d, stroke) => ({ viewBox: "0 0 16 16", d, source: "drawn", ...(stroke ? { stroke } : {}) });
const LINE = 2;

export const GLYPHS = {
  ...GESTURE_GLYPHS,
  apps: appsGlyph,
  check: { ...box("M5 10L9 14L15 6", LINE), viewBox: "0 0 20 20" },
  dash: { ...box("M6 10H14", 2 * LINE), viewBox: "0 0 20 20" },
  itemCheck: box("M3 8L6.5 11.5L12.5 4.5", LINE),
  down: box("M4 7L8 11L12 7", LINE),
  up: box("M4 10L8 6L12 10", LINE),
  right: box("M7 4L11 8L7 12", LINE),
  left: box("M9 4L5 8L9 12", LINE),
  plus: box("M7 3H9V7H13V9H9V13H7V9H3V7H7Z"),
  addColor: { ...box("M6 0H8V6H14V8H8V14H6V8H0V6H6Z"), viewBox: "0 0 14 14" },
  minus: box("M3 7H13V9H3Z"),
  close: box("M5 5L11 11M11 5L5 11", LINE),
  minimize: box("M4 10H12V12H4Z"),
  maximize: box("M4 4H12V12H4ZM6 6V10H10V6Z"),
  restore: box("M5 5H11V11H5ZM7 7V9H9V7Z"),
  search: box("M6.5 1A5.5 5.5 0 1 1 6.5 12A5.5 5.5 0 1 1 6.5 1ZM10.5 10.5L14 14", LINE),
  eye: box("M0 8C2 4.5 4.8 2 8 2S14 4.5 16 8C14 11.5 11.2 14 8 14S2 11.5 0 8ZM8 4A4 4 0 1 0 8 12A4 4 0 1 0 8 4ZM8 6A2 2 0 1 1 8 10A2 2 0 1 1 8 6Z"),
  clear: box(
    "M0 8L4.3 3.2C5 2.4 6 2 7 2H13A3 3 0 0 1 16 5V11A3 3 0 0 1 13 14H7C6 14 5 13.6 4.3 12.8Z" +
      "M10 6.6L8.7 5.3L7.3 6.7L8.6 8L7.3 9.3L8.7 10.7L10 9.4L11.3 10.7L12.7 9.3L11.4 8L12.7 6.7L11.3 5.3Z",
  ),
  volume: box("M1 6H4L8 2.5V13.5L4 10H1ZM10.5 5.5A3.5 3.5 0 0 1 10.5 10.5M12.5 3.5A6.3 6.3 0 0 1 12.5 12.5", 1.6),
  // The two signs in a switch that also shows its state without color.
  on: box("M7 2H9V14H7Z"),
  off: box("M8 4A4 4 0 1 1 8 12A4 4 0 1 1 8 4Z", LINE),
  locked: box("M4 7V5A4 4 0 0 1 12 5V7A2 2 0 0 1 14 9V14A1 1 0 0 1 13 15H3A1 1 0 0 1 2 14V9A2 2 0 0 1 4 7ZM6 7H10V5A2 2 0 0 0 6 5Z"),
  unlocked: box("M12 8A2 2 0 0 1 14 10V15A1 1 0 0 1 13 16H3A1 1 0 0 1 2 15V10A2 2 0 0 1 4 8H10V4A2 2 0 0 0 6 4V5A1 1 0 0 1 4 5V4A4 4 0 0 1 12 4Z"),
  play: box("M4 2.5L13 8L4 13.5Z"),
};
