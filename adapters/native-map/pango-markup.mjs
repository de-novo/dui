// The markup language of Pango, in which GTK applications write styled text:
// https://docs.gtk.org/Pango/pango_markup.html. A text with markup becomes texts and inline
// boxes with declarations. A tag or an attribute that is not here leaves the text unread.

const PIECE = /<(\/?)([a-z]+)((?:\s+[a-z_]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*>|([^<]+)/gy;
const ATTRIBUTE = /([a-z_]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g;
const ENTITIES = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'" };

// GTK counts 96 pixels to an inch, and Pango 1024 units to a point.
const PIXELS_PER_POINT = 96 / 72;
const UNITS_PER_POINT = 1024;
// One step of size, `PANGO_SCALE_LARGE`.
const STEP = 1.2;

const percent = (value) => ({ kind: "length", value, unit: "percent" });
const larger = ["fontSize", percent(100 * STEP)];
const smaller = ["fontSize", percent(100 / STEP)];
const TAGS = {
  b: [["fontWeight", 700]],
  big: [larger],
  i: [["fontStyle", "italic"]],
  s: [["textDecorationLine", "line-through"]],
  small: [smaller],
  tt: [["fontFamily", "monospace"]],
  u: [["textDecorationLine", "underline"]],
};

const WEIGHTS = { ultralight: 200, light: 300, normal: 400, bold: 700, ultrabold: 800, heavy: 900 };
const STYLES = new Set(["normal", "oblique", "italic"]);
const own = (table, key) => (Object.hasOwn(table, key) ? table[key] : undefined);

function colorOf(value) {
  return /^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(value) ? { kind: "color", value: value.toLowerCase() } : undefined;
}

function sizeOf(value) {
  if (value === "larger") return larger[1];
  if (value === "smaller") return smaller[1];
  const [, number, unit] = value.match(/^(\d+(?:\.\d+)?)(pt|%|)$/) ?? [];
  if (number === undefined) return;
  if (unit === "%") return percent(Number(number));
  return Number(number) * PIXELS_PER_POINT * (unit === "pt" ? 1 : 1 / UNITS_PER_POINT);
}

const weightOf = (value) => own(WEIGHTS, value) ?? (/^\d+$/.test(value) ? Number(value) : undefined);
const ATTRIBUTES = {
  weight: (value) => ["fontWeight", weightOf(value)],
  style: (value) => ["fontStyle", STYLES.has(value) ? value : undefined],
  size: (value) => ["fontSize", sizeOf(value)],
  foreground: (value) => ["color", colorOf(value)],
  background: (value) => ["backgroundColor", colorOf(value)],
  face: (value) => ["fontFamily", value],
  underline: (value) => ["textDecorationLine", own({ none: "none", single: "underline" }, value)],
  strikethrough: (value) => ["textDecorationLine", own({ true: "line-through", false: "none" }, value)],
};
// Every attribute has a long and a short name.
const NAMES = {
  font_weight: "weight", font_style: "style", font_size: "size", font_family: "face",
  fgcolor: "foreground", color: "foreground", bgcolor: "background",
};

function declarationsOf(tag, written) {
  if (tag !== "span") return written.trim() ? undefined : own(TAGS, tag);
  const found = [...written.matchAll(ATTRIBUTE)].map(([, name, double, single]) =>
    own(ATTRIBUTES, own(NAMES, name) ?? name)?.(double ?? single),
  );
  return found.every((pair) => pair && pair[1] !== undefined) ? found : undefined;
}

function plain(text) {
  let isKnown = true;
  const read = text.replace(/&(?:#x([0-9a-f]+)|#(\d+)|(\w+));/gi, (_, hex, decimal, name) => {
    const point = hex ? parseInt(hex, 16) : Number(decimal);
    const character = name ? own(ENTITIES, name) : point <= 0x10ffff ? String.fromCodePoint(point) : undefined;
    if (character === undefined) isKnown = false;
    return character ?? "";
  });
  return isKnown ? read : undefined;
}

/** The texts and styled boxes of a text with markup. `undefined` when a part of it is not
 * understood. */
export function pangoMarkup(value) {
  const root = { children: [] };
  const open = [root];
  let end = 0;
  for (const piece of value.matchAll(PIECE)) {
    const [whole, closing, tag, written, characters] = piece;
    end = piece.index + whole.length;
    const holder = open.at(-1);
    if (characters !== undefined) {
      const text = plain(characters);
      if (text === undefined) return;
      holder.children.push(text);
    } else if (closing) {
      if (open.length === 1 || holder.type !== tag) return;
      open.pop();
    } else {
      const declares = tag === "markup" ? [] : declarationsOf(tag, written);
      if (!declares) return;
      const node = { type: tag, declares: [["display", "inline"], ...declares], children: [] };
      holder.children.push(node);
      open.push(node);
    }
  }
  return end === value.length && open.length === 1 ? root.children : undefined;
}
