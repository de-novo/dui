// The styled texts of Compose: an `AnnotatedString`, whose styles hold between two places of the
// text, and content of the app that stands in the line of a text. Places count UTF-16 units.
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);
const inLine = (run) => ({ ...run, declares: [["display", "inline"], ...(run.declares ?? [])] });

/** A range of the text with its style, or `undefined` for one that says something else. */
function rangeOf(value, length) {
  const { item, start, end } = value?.arguments ?? {};
  const isRange = [start, end].every(Number.isInteger) && start >= 0 && start <= end && end <= length;
  return isRange && Array.isArray(item?.facts) ? { facts: item.facts, start, end } : undefined;
}

export const annotatedTextActions = {
  // A text and, in another argument, the styles of its ranges. A later range wins over an earlier one.
  styled(found, value, { rule, given }) {
    if (!isText(value)) return false;
    const spans = (given[rule.styled] ?? []).map((span) => rangeOf(span, value.length));
    if (spans.includes(undefined)) return false;
    if (!spans.length) return void found.children.push(value);
    const ends = [...new Set([0, value.length, ...spans.flatMap(({ start, end }) => [start, end])])].sort((a, b) => a - b);
    for (const [at, end] of ends.slice(1).entries()) {
      const facts = spans.filter((span) => span.start <= ends[at] && span.end >= end).flatMap((span) => span.facts);
      const text = value.slice(ends[at], end);
      found.children.push(facts.length ? inLine({ type: "SpanStyle", facts, children: [text] }) : text);
    }
  },
  // The part of a text between two places that other arguments name.
  piece(found, value, { rule, given }) {
    const [start = 0, end] = rule.piece.map((name) => given[name]);
    if (isText(value)) found.children.push(value.slice(start, end));
    else if (isNode(value) && start === 0 && end === undefined) found.children.push(value);
    else return false;
  },
  // A resource of the app by its text. The name of one says nothing about it.
  resource(found, value) {
    const texts = [value].flat();
    if (!texts.every((text) => isText(text) && !/^(?:[\w.]+\.)?R\.\w+\.\w+$/.test(text))) return false;
    found.children.push(...texts);
  },
};

// The place of the content in the line. The middle of a line or of a text has no name in the model.
const ALIGNED = { AboveBaseline: "baseline", Top: "top", Bottom: "bottom", TextTop: "text-top", TextBottom: "text-bottom" };

/** The box that a text leaves for content, as wide and high as the app says. */
function boxOf({ arguments: { placeholder, children } = {} }) {
  const { width, height, placeholderVerticalAlign: aligned = "AboveBaseline" } = placeholder?.arguments ?? {};
  const align = ALIGNED[isText(aligned) ? aligned.split(".").at(-1) : aligned];
  const sizes = [width, height].map((size) => (["sp", "em"].includes(size?.unit) && Number.isFinite(size.value) ? { kind: "length", value: size.value, unit: size.unit } : undefined));
  if (!align || sizes.includes(undefined)) return;
  const [wide, high] = sizes;
  const declares = [["display", "inline-block"], ["width", wide], ["height", high], ["overflowX", "hidden"], ["overflowY", "hidden"], ["verticalAlign", align]];
  return { type: "InlineTextContent", arguments: { children }, declares };
}

/** A text with the content that it holds in its line. `rules` names the argument that has the
 * content by its name (`map`) and the call that puts it in the text (`call`). What the map does
 * not have shows as the text in its place. */
export function withInlineContent(rules, node, nameOf) {
  const map = rules && node.arguments?.[rules.map];
  if (!map || typeof map !== "object") return node;
  let isKnown = true;
  const replaced = (value) => {
    if (Array.isArray(value)) return value.map(replaced);
    if (value === null || typeof value !== "object") return value;
    if (nameOf(value.type, { [rules.call]: true }) && Object.hasOwn(map, value.arguments?.id)) {
      const box = boxOf(map[value.arguments.id]);
      if (!box) isKnown = false;
      return box ?? value;
    }
    return Object.fromEntries(Object.entries(value).map(([name, inner]) => [name, replaced(inner)]));
  };
  const { [rules.map]: _, ...others } = node.arguments;
  const filled = replaced(others);
  return isKnown ? { ...node, arguments: filled } : node;
}
