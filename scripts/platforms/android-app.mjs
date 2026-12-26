// The resources of the small application in android-host/app, resolved as its layouts name them.
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { androidValue } from "../../adapters/native-map/android-kinds.mjs";

const SCRIPT = fileURLToPath(new URL("android_app.py", import.meta.url));
const COLOR = /^#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i;
const NAMED = /^@(?:\+)?((?:array|color|dimen|drawable)\/\w+)$/;

/// A length as `{value, unit}`, a color as its four bytes, a number or a plain word.
export function literal(raw) {
  const length = androidValue("resourceDimension", raw);
  if (length) return length;
  if (!COLOR.test(raw)) return raw !== "" && Number.isFinite(Number(raw)) ? Number(raw) : raw;
  const short = raw.length <= 5 ? raw.slice(1).replace(/./g, "$&$&") : raw.slice(1);
  const bytes = [...Buffer.from(short.length === 6 ? `ff${short}` : short, "hex")];
  return [...bytes.slice(1), bytes[0]];
}

/// What a drawable says of the view it is the background of, and not of its own picture.
const OPTICAL = /^opticalInset(?:Left|Top|Right|Bottom)$/;

const read = (attributes) =>
  Object.fromEntries(Object.entries(attributes).map(([name, raw]) => [name, literal(raw)]));

/// A drawable file in the form that dui-native-map/src/android/drawable converts.
function drawable({ tag, path, attributes, children }) {
  if (tag === "vector") return { drawable: "image", path };
  if (tag !== "shape") return undefined;
  const parts = children.map((one) => [one.tag, read(one.attributes)]);
  const { solid, ...others } = Object.fromEntries(parts);
  const own = Object.entries(read(attributes)).filter(([name]) => !OPTICAL.test(name));
  return { drawable: "shape", shape: "rectangle", ...Object.fromEntries(own), ...(solid ? { solid: solid.color } : {}), ...others };
}

/// Answers `{value, unit}` for a reference such as `@drawable/dashed`, and nothing for one that
/// the application does not define. A drawable that also says something of its view has that in
/// `sides`, by the name of the attribute.
export function appResources(folder) {
  const found = JSON.parse(execFileSync("python3", ["-I", SCRIPT, folder], { encoding: "utf8" }));
  return (raw) => {
    const one = found[raw?.match(NAMED)?.[1]];
    if (one === undefined) return undefined;
    if (Array.isArray(one)) return { value: one.map(literal) };
    if (typeof one !== "string") {
      const value = drawable(one);
      const sides = Object.entries(read(one.attributes)).filter(([name]) => OPTICAL.test(name));
      return value && { value, ...(sides.length ? { sides: Object.fromEntries(sides) } : {}) };
    }
    const value = literal(one);
    return value?.unit ? value : { value };
  };
}
