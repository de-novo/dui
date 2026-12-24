// A style of SwiftUI written as its class: `.listStyle(PlainListStyle())` is `.listStyle(.plain)`.
// The class has the name of the style before that of the modifier, and the style that the platform
// chooses itself is `Default…` there and `automatic` as a word.
const isBareNode = (value) => typeof value?.type === "string" && !Object.keys(value.arguments ?? {}).length;
const capital = (text) => text[0].toUpperCase() + text.slice(1);
const small = (text) => text[0].toLowerCase() + text.slice(1);

/** The word of a style that is given as a class without arguments; any other value as it is. */
export function styleWord(modifier, value) {
  if (!modifier.endsWith("Style") || !isBareNode(value)) return value;
  const name = value.type.split(".").at(-1);
  const kind = capital(modifier);
  if (!name.endsWith(kind) || name === kind) return value;
  const word = small(name.slice(0, -kind.length));
  return word === "default" ? "automatic" : word;
}

/** The arguments of a modifier with the word for each such class. */
export const styleWords = (modifier, given) => Object.fromEntries(Object.entries(given).map(([label, value]) => [label, styleWord(modifier, value)]));
