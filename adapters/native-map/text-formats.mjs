// The sheet of text formats (UITextFormattingViewController): its rows of components, and which
// of their buttons are on for the format of the text.
import { WEIGHTS } from "./native-values.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const lastName = (value) => (isText(value) ? value.split(".").at(-1) : value);
const asList = (value) => (value == null ? [] : [value].flat());

/// The places of the buttons that an alignment and a list turn on.
const ALIGNMENTS = { left: 0, center: 1, right: 2, justified: 3 };
const LISTS = { disc: 0, hyphen: 1, decimal: 2 };
const STYLES = "formattingStyles";

/** The rows of a sheet. A row that holds the component of the styles shows the styles of the
 * application, with the one the text has turned on. */
export function formatRows(found, configuration, { rule, given }) {
  if (!isNode(configuration)) return false;
  const { groups, [STYLES]: styles = [] } = configuration.arguments ?? {};
  if (groups === undefined) return;
  if (!Array.isArray(groups) || !groups.every(isNode) || !asList(styles).every(isNode)) return false;
  const chosen = given[rule.formatRows]?.arguments?.formattingStyleKey;
  const shown = asList(styles).map((style) => ({ ...style, arguments: { ...style.arguments, isSelected: chosen !== undefined && style.arguments?.styleKey === chosen } }));
  const isStyles = (component) => lastName(component?.arguments?.componentKey) === STYLES;
  const rows = groups.map((group) => {
    const components = asList(group.arguments?.components);
    return components.some(isStyles) ? { ...group, arguments: { ...group.arguments, components: components.flatMap((component) => (isStyles(component) ? shown : [component])) } } : group;
  });
  (found.slots.content ??= []).push(...rows);
}

/** The facts of a font as the value readers give them (native-values.mjs). */
function fontFacts(font) {
  const weight = own(WEIGHTS, font?.weight?.value);
  const isKnown = weight !== undefined && font.size?.unit === "dp";
  return isKnown ? { isBold: weight >= WEIGHTS.semibold, isItalic: font.italic?.value === true, size: font.size.value, weight } : undefined;
}

// An underline or a line through the text, as its name or the number of its pattern.
const isLine = (value) => value != null && value !== 0 && lastName(value) !== "none" && !(Array.isArray(value) && !value.length);

/** The format that the attributes of a text say, under the names of a descriptor. */
function ofAttributes({ font, foregroundColor, underlineStyle, strikethroughStyle, paragraphStyle, ...rest }) {
  if (Object.keys(rest).length || (paragraphStyle != null && !isNode(paragraphStyle))) return;
  const { alignment, textLists, ...other } = paragraphStyle?.arguments ?? {};
  if (Object.keys(other).length) return;
  return {
    fonts: asList(font),
    textColors: asList(foregroundColor),
    underlinePresent: isLine(underlineStyle),
    strikethroughPresent: isLine(strikethroughStyle),
    textAlignments: asList(alignment),
    textLists: asList(textLists).map((one) => one?.arguments?.markerFormat),
  };
}

/** The attributes of a text, or of a `range` of it (its start and its length). A text with several
 * formats has `runs`, each with a range of its own; only one of them may lie in the range. */
function attributesIn({ attributes, runs }, range) {
  if (!Array.isArray(runs)) return attributes;
  const [start, length] = range ?? [0, Infinity];
  const inside = runs.filter(({ range: [from, long] }) => from < start + length && start < from + long);
  return inside.length === 1 ? inside[0].attributes : undefined;
}

/** The format that a descriptor holds itself, or that of the attributes or the text it is made of. */
function formatOf(descriptor) {
  const { attributes, string, range, ...said } = descriptor.arguments ?? {};
  const given = attributes ?? attributesIn(string?.arguments ?? {}, range);
  if (given === undefined) return string === undefined ? said : undefined;
  const read = ofAttributes(isNode(given) ? (given.arguments ?? {}) : given);
  return read && { ...read, ...said };
}

/** The place of the one name in a list, `null` for an empty list, and nothing for a text with
 * several or with one that has no button. */
function placeIn(names, table) {
  const all = asList(names);
  if (!all.length) return null;
  const [name] = all.map((one) => lastName(own(one?.arguments, "nsTextAlignment") ?? one));
  return all.length === 1 ? own(table, name) : undefined;
}

/** What the format of the text turns on: numbers of the sheet, and the color of the text. */
export function formatFacts(found, descriptor) {
  if (descriptor === null) return;
  const format = isNode(descriptor) && formatOf(descriptor);
  if (!format) return false;
  const { fonts, textColors, underlinePresent, strikethroughPresent, textAlignments, textLists, formattingStyleKey: _, ...rest } = format;
  const [font, color] = [asList(fonts), asList(textColors)];
  const places = { alignment: placeIn(textAlignments, ALIGNMENTS), list: placeIn(textLists, LISTS) };
  const facts = font.length === 1 ? fontFacts(font[0]) : {};
  if (Object.keys(rest).length || font.length > 1 || color.length > 1 || !facts || Object.values(places).includes(undefined)) return false;
  const on = { bold: facts.isBold, italic: facts.isItalic, underline: underlinePresent, strikethrough: strikethroughPresent };
  for (const [name, isOn] of Object.entries(on)) if (isOn) found.numbers[name] = 1;
  for (const [name, place] of Object.entries(places)) if (place !== null) found.numbers[name] = place;
  if (color.length) found.style.push(["accentColor", { kind: "color", value: color[0].toLowerCase() }]);
}

/** How a style of the application writes its name: the size and the weight of its font. */
export function formatWord(found, attributes) {
  const format = attributes && typeof attributes === "object" && formatOf({ arguments: { attributes } });
  const facts = format && fontFacts(format.fonts[0]);
  if (!facts || format.textColors.length || facts.isItalic || format.underlinePresent || format.strikethroughPresent) return false;
  Object.assign(found.numbers, { "font-size": facts.size, "font-weight": facts.weight });
}
