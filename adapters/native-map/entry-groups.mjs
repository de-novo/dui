// Lists whose entries can stand in loops and tuples, such as the columns of a SwiftUI table.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** The entries without what stands around them: `groups` names, for each class of that sort,
 * the argument that holds its entries, or several of which it has one.
 * A group whose entries nobody gave stays as it is, so that it is reported. */
export const ungrouped = (entries, groups = {}) =>
  [entries ?? []].flat().flatMap((entry) => {
    const holds = own(groups, entry?.type);
    const name = holds && [holds].flat().find((one) => own(entry.arguments, one) !== undefined);
    return name ? ungrouped(own(entry.arguments, name), groups) : [entry];
  });
