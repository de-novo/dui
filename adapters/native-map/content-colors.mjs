// The two colors that Compose hands down to content: the content color, which its texts and icons
// take, and the color of the text style, which only its texts take. `contentColors` of
// rules/input/content says which calls provide them.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (name) => name.split(".").at(-1);
const hasColor = ({ facts = [], arguments: given = {} }) => (given.color ?? undefined) !== undefined || facts.some(({ path, value }) => lastName(path) === "color" && (value ?? undefined) !== undefined);

/** A text that stands in a style with a color is a call of its own, which takes the color. */
export function asCall(rules, item, texts) {
  return rules && texts?.length ? { type: rules.text.type, arguments: { [rules.text.argument]: item } } : item;
}

/** The widget with the colors that are for it, and as `texts` the facts that are for the texts in
 * it: those around it (`around`), unless it provides others. */
export function withContentColors(rules, node, { around = [], nameOf }) {
  if (!rules) return { node };
  const isA = (names) => own(names, nameOf(node.type, names)) === true;
  if (isA(rules.resets)) return { node, texts: [] };
  if (isA(rules.texts)) return { node: around.length && !hasColor(node) ? { ...node, facts: [...around, ...(node.facts ?? [])] } : node, texts: [] };
  if (!isA(rules.providers) || !node.facts) return { node, texts: around };
  const texts = node.facts.filter(({ path }) => rules.styles.includes(path));
  const facts = node.facts.filter((fact) => !texts.includes(fact)).map((fact) => ({ ...fact, path: own(rules.content, fact.path) ?? fact.path }));
  return { node: { ...node, facts }, texts: texts.length ? texts : around };
}
