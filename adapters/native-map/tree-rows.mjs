// The rows of a Flutter `TreeSliver` that has no builder of its own: the text of each node, and an
// arrow in front of a node with children. Only the children of an expanded node have a row.
//
// https://api.flutter.dev/flutter/widgets/TreeSliver/defaultTreeNodeBuilder.html
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const TURNED = { kind: "transforms", operations: [{ rotate: { degrees: 90 } }] };

/** The nodes with a row, from the top down, or `undefined` when one of them is not known. */
function shownNodes(nodes) {
  if (!Array.isArray(nodes) || !nodes.every(isNode)) return;
  const rows = nodes.map(({ arguments: { content, children = [], expanded = false } = {} }) => {
    const below = expanded ? shownNodes(children) : [];
    return below && [{ content, isParent: children.length > 0, isOpen: expanded }, ...below];
  });
  return rows.includes(undefined) ? undefined : rows.flat();
}

function arrow(isOpen) {
  const icon = { type: "widgets.IconData", arguments: { codePoint: 0x25ba, fontFamily: "Roboto" } };
  return { type: "widgets.Icon", arguments: { icon }, declares: [["fontSize", 14], ...(isOpen ? [["transform", TURNED]] : [])] };
}

// Padding of 8 in a row that is 40 high.
function row({ content, isParent, isOpen }) {
  const box = [["display", "flex"], ["alignItems", "center"], ["justifyContent", "center"], ["width", 30], ["height", 24]];
  const place = { type: "SizedBox", declares: box, children: isParent ? [arrow(isOpen)] : [] };
  const sides = ["Top", "Bottom", "Start", "End"].map((side) => [`padding${side}`, 8]);
  return { type: "Row", declares: [["display", "flex"], ["alignItems", "center"], ["gap", 8], ["height", 40], ...sides], children: [place, content] };
}

export const treeActions = {
  treeRows(found, value, { given }) {
    // The app's own builder makes the rows.
    if (given.treeNodeBuilder !== undefined) return;
    const nodes = shownNodes(value);
    if (!nodes?.every(({ content }) => typeof content === "string" || typeof content === "number")) return false;
    found.children.push(...nodes.map((node) => row({ ...node, content: String(node.content) })));
  },
};
