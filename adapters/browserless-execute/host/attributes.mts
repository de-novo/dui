/**
 * The values of the attributes of an element by their names. The last of two with one name counts.
 * The Rust DOM has its own form in `adapters/rust-dom/replaced.mts`.
 */
export function attributeValues(node: Element) {
  const values: Record<string, string> = {};
  for (const attribute of node.attributes) values[attribute.name] = attribute.value;
  return values;
}
