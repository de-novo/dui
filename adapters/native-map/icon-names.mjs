// Which drawing a published icon name stands for, from the tables in rules/icons. A name
// that no table has gives null: the caller reports it and never guesses a code point.
import { readFileSync } from "node:fs";

const tables = new Map();
function table(name) {
  if (!tables.has(name)) {
    const url = new URL(`../../rules/icons/${name}.v1.json`, import.meta.url);
    const data = JSON.parse(readFileSync(url, "utf8"));
    data.turning = new Set((data.mirrored ?? "").split(" "));
    tables.set(name, data);
  }
  return tables.get(name);
}

/** The code point of an icon in one style of a table, as a character. */
function character(data, icon, style) {
  const points = Object.hasOwn(data.icons, icon) ? data.icons[icon].split(" ") : [];
  const point = points.length === 1 ? points[0] : points[style];
  return point && point !== "-" ? String.fromCodePoint(Number.parseInt(point, 16)) : null;
}

const glyph = (set, name, character, families, mirrored = false) =>
  character && { symbol: { set, name, glyph: { character, families } }, mirrored };

/** `Icons.home_outlined`: Flutter's own copy of the font holds all four styles. */
function flutterMaterial(name) {
  const data = table("flutter-material-icons");
  const suffix = name.match(/_(outlined|rounded|sharp)$/)?.[1];
  const style = suffix ? data.styles.indexOf(suffix) : 0;
  const base = suffix ? name.slice(0, -suffix.length - 1) : name;
  return glyph(data.set, name, character(data, base, style), [data.fonts[style]], data.turning.has(name));
}

function cupertino(name) {
  const data = table("cupertino-icons");
  // The `fontPackage` of the constants. Flutter registers the family with this prefix.
  const families = [data.fonts[0], `packages/${data.package}/${data.fonts[0]}`];
  return glyph(data.set, name, character(data, name, 0), families, data.turning.has(name));
}

// `PlatformAdaptiveIcons` picks a second name on iOS and macOS.
const ADAPTIVE = { arrow_back: "arrow_back_ios", arrow_forward: "arrow_forward_ios", flip_camera: ["flip_camera_android", "flip_camera_ios"], more: ["more_vert", "more_horiz"], share: ["share", "ios_share"] };
function adaptive(name, apple) {
  if (apple === undefined) return null;
  const [, base, suffix = ""] = name.match(/^(.*?)((?:_(?:outlined|rounded|sharp))?)$/);
  const pair = Object.hasOwn(ADAPTIVE, base) && ADAPTIVE[base];
  if (!pair) return null;
  const names = Array.isArray(pair) ? pair : [base, pair];
  return flutterMaterial(names[apple ? 1 : 0] + suffix);
}

/** `AnimatedIcons.menu_close` at one of its two settled states. */
function animated(name, progress) {
  const data = table("flutter-animated-icons");
  const icon = Object.hasOwn(data.icons, name) && data.icons[name];
  const paths = icon && { 0: icon.start, 1: icon.end }[progress];
  if (!paths) return null;
  const [width, height] = icon.size;
  return { symbol: { set: data.set, name, drawing: { width, height, paths } }, mirrored: !!icon.mirrored };
}

/** The Kotlin name Compose gives a Material icon: `arrow_back` is `ArrowBack`. */
const kotlin = (name) => {
  const text = name.split("_").map((part) => part.slice(0, 1).toUpperCase() + part.slice(1)).join("");
  return /^\d/.test(text) ? "_" + text : text;
};
let compose;
/** `Icons.Outlined.Home`, `Icons.AutoMirrored.Filled.ArrowBack`, `Icons.Default.Add`. */
function composeIcon(name) {
  const data = table("material-icons");
  compose ??= new Map(Object.keys(data.icons).map((icon) => [kotlin(icon).toLowerCase(), icon]));
  const parts = name.match(/^(AutoMirrored\.)?(Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.(\w+)$/);
  const icon = parts && compose.get(parts[3].toLowerCase());
  if (!icon) return null;
  const style = data.styles.indexOf(parts[2] === "Default" ? "filled" : parts[2].toLowerCase());
  return glyph(data.set, `${data.styles[style]}/${icon}`, character(data, icon, style), [data.fonts[style]], !!parts[1]);
}

function materialSymbol(name, style = "outlined") {
  const data = table("material-symbols");
  const font = data.fonts[data.styles.indexOf(style)];
  return font ? glyph(data.set, name, character(data, name, 0), [font]) : null;
}

/** A WinUI `Symbol` member or a name of the Segoe catalogue. */
function segoe(name) {
  const data = table("segoe-icons");
  const point = [data.symbols, data.icons].find((names) => Object.hasOwn(names, name))?.[name];
  return glyph("segoe-fluent-icons", name, point && String.fromCodePoint(Number.parseInt(point, 16)), data.fonts);
}

/** The set a name comes from: the constant the source wrote, or the argument it filled. */
const SETS = {
  flutter(name, { apple, progress }) {
    const [, owner, icon] = name.match(/^(?:material\.|cupertino\.)?(Icons|CupertinoIcons|AnimatedIcons|PlatformAdaptiveIcons|Icons\.adaptive)\.(\w+)$/) ?? [];
    if (owner === "Icons") return flutterMaterial(icon);
    if (owner === "CupertinoIcons") return cupertino(icon);
    if (owner === "AnimatedIcons") return animated(icon, progress ?? 0);
    return owner ? adaptive(icon, apple) : null;
  },
  compose: (name) => composeIcon(name.replace(/^(androidx\.compose\.material\.icons\.)?Icons\./, "")),
  segoe,
  "material-symbols": (name, { style }) => materialSymbol(name, style),
  // The operating system holds these pictures. The renderer asks it by name.
  "sf-symbols": (name) => (/^[a-z0-9.]+$/.test(name) ? { symbol: { set: "sf-symbols", name }, mirrored: false } : null),
  // Icon Naming Specification: ASCII letters, digits, `-`, `_` and `.`.
  freedesktop: (name) =>
    /^[a-zA-Z0-9._-]+$/.test(name)
      ? { symbol: { set: "freedesktop", name }, mirrored: false }
      : null,
};

/** `{symbol, mirrored}` for the name of an icon, or null when the set has no such name. */
export function iconSymbol(set, name, options = {}) {
  return (typeof name === "string" && SETS[set]?.(name, options)) || null;
}
