// The marks of the views as plain geometry at the places the pictures of the host show.
const drawn = (size, d, stroke) => ({ viewBox: `0 0 ${size} ${size}`, d, source: "drawn", ...(stroke ? { stroke } : {}) });

export const GLYPHS = {
  /// The mark of a checked box is a hole.
  checkedBox: drawn(18, "M2 0H16A2 2 0 0 1 18 2V16A2 2 0 0 1 16 18H2A2 2 0 0 1 0 16V2A2 2 0 0 1 2 0ZM16 5L14.6 3.6L7 11.2L3.4 7.6L2 9L7 14Z"),
  // Bars with straight ends, two units wide.
  chevronLeft: drawn(24, "M15.4 7.4L14 6L8 12L14 18L15.4 16.6L10.8 12Z"),
  chevronRight: drawn(24, "M8.6 7.4L10 6L16 12L10 18L8.6 16.6L13.2 12Z"),
  clear: drawn(24, "M19 6.4L17.6 5L12 10.6L6.4 5L5 6.4L10.6 12L5 17.6L6.4 19L12 13.4L17.6 19L19 17.6L13.4 12Z"),
  search: drawn(24, "M9.5 3A6.5 6.5 0 1 1 9.5 16A6.5 6.5 0 1 1 9.5 3ZM9.5 5A4.5 4.5 0 1 0 9.5 14A4.5 4.5 0 1 0 9.5 5ZM14.7 14H15.5L20.5 19L19 20.5L14 15.5V14.7L13 13.7L13.7 13Z"),
  /// The left half of a star. The view draws it under every filled star, a little lower.
  starHalf: drawn(48, "M24 4.9V35.4L11.6 42.9L14.9 28.8L4 19.4L18.4 18.1Z"),
  keyboard: drawn(24, "M4 5H20A2 2 0 0 1 22 7V17A2 2 0 0 1 20 19H4A2 2 0 0 1 2 17V7A2 2 0 0 1 4 5ZM5 8V10H7V8ZM8 8V10H10V8ZM11 8V10H13V8ZM14 8V10H16V8ZM17 8V10H19V8ZM5 11V13H7V11ZM8 11V13H10V11ZM11 11V13H13V11ZM14 11V13H16V11ZM17 11V13H19V11ZM8 15V17H16V15Z"),
};
