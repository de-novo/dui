// The tables that say what each argument of a native widget means: rules/input/content.v1.json,
// and in rules/input/content one file for each concept that has rules in several classes. A class
// can be in several files, each with other arguments.
import { readdirSync, readFileSync } from "node:fs";

const main = new URL("../../rules/input/content.v1.json", import.meta.url);
const folder = new URL("../../rules/input/content/", import.meta.url);
const read = (url) => JSON.parse(readFileSync(url, "utf8"));
/** The depth of the sections of a platform, under the platforms themselves. */
const SECTIONS = 2;
const isTable = (value) => Boolean(value) && typeof value === "object" && !Array.isArray(value);

/** The files of one concept each, by name. */
export const conceptTables = () => readdirSync(folder).sort().map((name) => [name, read(new URL(name, folder))]);

/** Names of both tables, one level down for each of `depth`. A section that is a list, such as
 * `callsOf`, has the entries of both files. */
function joined(base, more, depth) {
  const output = { ...base };
  for (const [name, value] of Object.entries(more)) {
    const before = base[name];
    if (depth === SECTIONS && Array.isArray(value) && Array.isArray(before)) output[name] = [...before, ...value];
    else output[name] = depth && isTable(value) && isTable(before) ? joined(before, value, depth - 1) : value;
  }
  return output;
}

function contentTables() {
  const { platforms, inputs } = read(main);
  return conceptTables().reduce(
    (tables, [, concept]) => ({
      // A platform, a section such as `types`, a class.
      platforms: joined(tables.platforms, concept.platforms, SECTIONS + 1),
      // The first rule that fits an input decides, and that of a concept is the more exact one.
      inputs: Object.fromEntries(Object.entries(tables.inputs).map(([platform, rules]) => [platform, [...(concept.inputs?.[platform] ?? []), ...rules]])),
    }),
    { platforms, inputs },
  );
}

export const { platforms, inputs } = contentTables();
