// The parts of a text with several styles, pictures or views in it. Each stands in the line.
const isText = (value) => typeof value === "string";
const isNode = (value) => !!value && typeof value === "object" && isText(value.type);

const inLine = (run) => (isText(run) ? run : { ...run, declares: [["display", "inline"], ...(run.declares ?? [])] });

/** The runs of an attributed string as inline children. */
export function runs(found, value) {
  if (!Array.isArray(value) || !value.every((run) => isText(run) || isNode(run))) return false;
  found.children.push(...value.map(inLine));
}
