// The marks of the views as plain geometry at the places the pictures of the host show.
const drawn = (size, d, stroke) => ({ viewBox: `0 0 ${size} ${size}`, d, source: "drawn", ...(stroke ? { stroke } : {}) });

export const GLYPHS = {
  /// The mark of a checked box is a hole.
  checkedBox: drawn(18, "M2 0H16A2 2 0 0 1 18 2V16A2 2 0 0 1 16 18H2A2 2 0 0 1 0 16V2A2 2 0 0 1 2 0ZM16 5L14.6 3.6L7 11.2L3.4 7.6L2 9L7 14Z"),
  keyboard: drawn(24, "M4 5H20A2 2 0 0 1 22 7V17A2 2 0 0 1 20 19H4A2 2 0 0 1 2 17V7A2 2 0 0 1 4 5ZM5 8V10H7V8ZM8 8V10H10V8ZM11 8V10H13V8ZM14 8V10H16V8ZM17 8V10H19V8ZM5 11V13H7V11ZM8 11V13H10V11ZM11 11V13H13V11ZM14 11V13H16V11ZM17 11V13H19V11ZM8 15V17H16V15Z"),
};
