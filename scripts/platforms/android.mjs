import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { readControl } from "../../adapters/native-map/controls.mjs";
import { siblingFacts } from "../../adapters/native-map/relative-layout.mjs";
import { convertElement } from "./convert.mjs";

const LITERALS = { true: true, false: false };

// A `<Switch android:checked="true"/>` draws a complete control. Attributes the control does
// not know, and references to resources, stay in `attributes`.
function controlOf({ tag, attributes }, literals) {
  const args = {};
  for (const [name, raw] of Object.entries(literals)) {
    if (/^[@?]/.test(raw)) continue;
    const number = /^[+-]?[0-9.]+$/.test(raw) ? Number(raw) : NaN;
    args[name] = Object.hasOwn(LITERALS, raw) ? LITERALS[raw] : raw;
    if (Number.isFinite(number) && !/text|hint|title/i.test(name)) args[name] = number;
  }
  const style = attributes.style?.match(/progressBarStyleHorizontal|ProgressBar\.Horizontal/)
    ? "progressBarStyleHorizontal"
    : undefined;
  const read = readControl({ platform: "android", type: tag, arguments: args, style });
  if (!read) return {};
  const texts = Object.fromEntries(
    Object.entries(read.slots).map(([slot, content]) => [slot, content.join("")]),
  );
  return { control: read.control, ...(Object.keys(texts).length ? { controlTexts: texts } : {}) };
}

// The text direction of an element: its own `layoutDirection`, else the one it inherits.
// Without either the locale decides, which `direction` supplies.
function directions(elements, direction) {
  const list = [];
  for (const { parent, literals } of elements) {
    const own = literals.layoutDirection;
    if (own === "ltr" || own === "rtl") list.push(own);
    else list.push(own === "locale" || parent === null ? direction : list[parent]);
  }
  return list;
}
// The parent places these with its own direction. A view reads all others with its own.
const PLACED = /^R\.attr\.layout_(gravity|align|to(Left|Right|Start|End)Of|above|below)/;

// `options.direction` is the text direction of the locale and `options.values` holds the
// values of the app's theme under names such as `R.attr.colorPrimary`.
export function androidLayout(file, input, { direction, values } = {}) {
  const script = fileURLToPath(
    new URL("../../adapters/native-map/android_xml.py", import.meta.url),
  );
  const elements = JSON.parse(
    execFileSync("python3", ["-I", script, "--", file], {
      input,
      encoding: "utf8",
      maxBuffer: 32 * 1024 * 1024,
      stdio: ["pipe", "pipe", "pipe"],
    }),
  );
  const bytes = Buffer.from(input);
  // Attribute spans come from the XML parser, in byte order for this element.
  const span = (sources) => {
    const { syntax, location } = sources[0];
    const end = sources.at(-1).location.end;
    return {
      syntax,
      text: bytes.subarray(location.start, end).toString("utf8"),
      location: { ...location, end },
    };
  };
  const sides = directions(elements, direction);
  const siblings = siblingFacts(elements, sides);
  return elements.map((source, index) => {
    const { facts: _facts, literals, ...element } = source;
    const parent = elements[element.parent];
    const container = parent && { tag: parent.tag, orientation: parent.literals.orientation };
    const known = siblings.facts[index].map((fact) => ({
      ...fact,
      container,
      direction: PLACED.test(fact.path) && parent ? sides[element.parent] : sides[index],
    }));
    const converted = convertElement(known, span, { unordered: true, values });
    const constraint = siblings.constraints.get(index);
    if (constraint)
      converted.style.push({
        property: "edgeConstraint",
        from: constraint.from,
        value: { kind: "keyword", value: `"${constraint.text}"` },
      });
    return { ...element, ...controlOf(element, literals), ...converted };
  });
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  console.log(JSON.stringify(androidLayout(process.argv[2], readFileSync(0))));
}
