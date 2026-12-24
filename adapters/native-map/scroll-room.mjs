// A scroll view of a toolkit measures its content without a limit in the direction it scrolls, so
// nothing in it gives way. A flex container of the model would shrink its children to its own
// length instead.
const ALONG = { column: "overflowY", "column-reverse": "overflowY", row: "overflowX", "row-reverse": "overflowX" };

/** Keeps the length of each child of a container that scrolls along its own direction. `style`
 * has the declarations of the container. */
export function withoutLimit(children, style, from) {
  const wordOf = (property) => style.findLast((one) => one.property === property)?.value.value;
  if (!["auto", "scroll"].includes(wordOf(ALONG[wordOf("direction")]))) return;
  for (const child of children) {
    if (child.kind !== "element" || child.style?.some(({ property }) => property === "shrink")) continue;
    child.style = [...(child.style ?? []), { property: "shrink", value: { kind: "number", value: 0 }, from }];
  }
}
