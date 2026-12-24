// What GTK's font chooser shows for the font that the app chose: its row in the list, and its size
// on the slider and in the field beside it. The text of a font is that of
// https://docs.gtk.org/Pango/type_func.FontDescription.from_string.html: families, words for the
// style, and the size. Which fonts are installed is a fact of the machine, so the state gives the
// names of the rows; the reference host (scripts/platforms/gtk-host, case `font-picker`) shows the
// list from the chosen one on.
const STYLES = new Set(
  "normal roman oblique italic small-caps all-small-caps petite-caps all-petite-caps unicase title-caps thin ultra-light extra-light light semi-light demi-light book regular medium semi-bold demi-bold bold ultra-bold extra-bold heavy black ultra-black extra-black ultra-condensed extra-condensed condensed semi-condensed semi-expanded expanded extra-expanded ultra-expanded".split(" "),
);
const plain = (name) => name.toLowerCase().replaceAll("-", "");
const KNOWN = new Set([...STYLES].map(plain));

/** `Adwaita Sans Bold 11` as its name, its words for the style and its size in points. */
export function fontOf(text) {
  const words = text.trim().split(/\s+/);
  const last = words.at(-1);
  const size = /^\d+(\.\d+)?$/.test(last) ? Number(words.pop()) : undefined;
  // A size in pixels, variations and features are not on show.
  if (!words.length || words.some((word) => /^[@#]|^\d+(\.\d+)?px$/.test(word))) return undefined;
  let at = words.length;
  while (at > 1 && KNOWN.has(plain(words[at - 1]))) at -= 1;
  return { family: words.slice(0, at).join(" ").replace(/,$/, ""), style: words.slice(at).join(" "), size };
}

// https://docs.gtk.org/Pango/enum.Weight.html
const WEIGHTS = { thin: 100, ultralight: 200, extralight: 200, light: 300, semilight: 350, demilight: 350, book: 380, medium: 500, semibold: 600, demibold: 600, bold: 700, ultrabold: 800, extrabold: 800, heavy: 900, black: 900, ultrablack: 1000, extrablack: 1000 };

/** A name of the list in the font that it names. */
function face(name) {
  const { family, style } = fontOf(name) ?? {};
  if (!family) return name;
  const words = style.split(" ").map(plain);
  const slant = words.find((word) => word === "italic" || word === "oblique");
  const weight = words.map((word) => WEIGHTS[word]).find(Boolean) ?? 400;
  const declares = [["fontFamily", family], ["fontWeight", weight], ...(slant ? [["fontStyle", slant]] : [])];
  return { type: "GtkFontFace", declares, children: [name] };
}

/** The rows from the chosen one on. A font without words for its style is the regular one. */
function rowsFrom(fonts, { family, style }) {
  const wanted = plain(`${family} ${style || "Regular"}`);
  const at = fonts.findIndex((name) => plain(name) === wanted);
  return at < 0 ? undefined : fonts.slice(at);
}

export const gtkFontsActions = {
  /** `pickedFont` names the argument with the rows of the list. */
  pickedFont(found, value, { rule, given }) {
    const font = typeof value === "string" ? fontOf(value) : undefined;
    if (!font) return false;
    const fonts = given[rule.pickedFont];
    const rows = Array.isArray(fonts) ? rowsFrom(fonts, font) : undefined;
    if (fonts !== undefined && !rows) return false;
    if (rows) {
      found.children.push(...rows.map(face));
      Object.assign(found.numbers, { chosen: 0, "every-font": 1 });
    }
    if (font.size !== undefined) {
      found.numbers.size = font.size;
      found.slots.size = [String(font.size)];
    }
  },
};
