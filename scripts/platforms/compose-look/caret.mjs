// The caret of a field being typed into, as Compose draws it in the picture taken while it
// is on: a line in the color of the focus. It takes no room, so the text keeps its place.

/// A caret is this wide (text-field-compose-label-focused-light@2x, columns 48 and 49).
const WIDTH = 1;

/// A caret `height` dp tall, `top` dp under the top of the line it stands in.
export const caret = (color, height, { top = 0, ...more } = {}) => ({
  name: "caret-place",
  style: { width: 0, height: 0, alignSelf: "start" },
  parts: [{ name: "caret", style: { position: "absolute", left: 0, top, width: WIDTH, height, background: color } }],
  ...more,
});
