// What the sheet that shares things says about them (UIActivityViewController).
const isText = (value) => typeof value === "string";

/** The host of a web address, which iOS writes under the title of its page. */
function hostOf(item) {
  const { string } = item?.type === "Foundation.URL" ? (item.arguments ?? {}) : {};
  return isText(string) && URL.canParse(string) ? new URL(string).host : "";
}

/** One text, or one address of a page. What the sheet says about several things or about a
 * file is not measured. */
export function sharedItems(found, items, { rule }) {
  const [item] = Array.isArray(items) && items.length === 1 ? items : [];
  const host = hostOf(item);
  if (!isText(item) && !host) return false;
  if (host) found.variant = "link";
  (found.slots[rule.sharedItems] ??= []).push(host || item);
}
