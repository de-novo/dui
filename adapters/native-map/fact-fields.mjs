// The fields of a value that an app writes as an object. A caller gives a field of a field
// inside its object or under a name with dots (`topLeft.x`), and each value bare or as
// `{ value }`.
const isNode = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const isWrapped = (value) => isNode(value) && Object.keys(value).join() === "value";

/** The object with every field in its place and bare; a length keeps its unit. */
export function plainFields(value) {
  if (isWrapped(value)) return plainFields(value.value);
  if (Array.isArray(value)) return value.map(plainFields);
  if (!isNode(value)) return value;
  const found = {};
  for (const [name, item] of Object.entries(value)) {
    const keys = name.split(".");
    const last = keys.pop();
    let holder = found;
    for (const key of keys) holder = holder[key] = { ...holder[key] };
    const field = plainFields(item);
    holder[last] = isNode(field) && isNode(holder[last]) ? { ...holder[last], ...field } : field;
  }
  return found;
}
