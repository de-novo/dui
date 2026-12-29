// jsdom calls the selector hooks with implementations and element methods
// with wrappers. Never substitute a wrapper in a matcher result.
import { isElement, isFragment, nodeKind } from "../host/node-type.mts";
import { asWrapper } from "./state.mts";
import { rules, popover as p } from "../worker-rules.mts";
export type TreeNode = Node & { _children?(): Iterable<Node> };
export function elementChildren(node: TreeNode) {
  const children = node._children ? [...node._children()] : [...(node.childNodes ?? [])];
  return children.filter((child): child is Element => isElement(asWrapper(child)));
}
function shadowParent(node: Node): Node | null {
  return node.parentNode ?? (isFragment(node) ? ((node as ShadowRoot).host ?? null) : null);
}
export function isShadowIncludingInclusiveDescendant(node: EventTarget | null, ancestor: Node) {
  for (let current = node as Node | null; current; current = shadowParent(current))
    if (current === ancestor) return true;
  return false;
}
export function isShadowIncludingDescendant(node: Node, ancestor: Node) {
  return node !== ancestor && isShadowIncludingInclusiveDescendant(node, ancestor);
}
export function shadowIncludingAncestors(node: Node) {
  const ancestors: Node[] = [];
  for (let current = shadowParent(node); current; current = shadowParent(current))
    ancestors.push(current);
  return ancestors;
}
export function retarget(target: Element | null, against: EventTarget | null) {
  let result = asWrapper(target);
  const other = asWrapper(against);
  while (result && nodeKind(result)) {
    const root = result.getRootNode() as ShadowRoot;
    if (
      !isFragment(root) ||
      !root.host ||
      (nodeKind(other) && isShadowIncludingInclusiveDescendant(other, root))
    )
      return result;
    result = root.host;
  }
  return result;
}
function flatParent(node: Node): Node | null {
  const slot = (node as Element).assignedSlot;
  if (slot) return slot;
  const parent = node.parentNode;
  return isFragment(parent) ? ((parent as ShadowRoot).host ?? parent) : parent;
}
export function isFlatTreeDescendant(node: Node, ancestor: Node) {
  for (let current = flatParent(node); current; current = flatParent(current))
    if (current === ancestor) return true;
  return false;
}

// Consume synchronously so nested DOM callbacks unwind in stack order.
export function firstDescendantElement(
  element: Node,
  predicate: (candidate: Element) => boolean,
  limited?: (candidate: Element) => boolean,
  shadows = false,
): Element | null {
  const levels = [elementChildren(element)];
  let action = rules.dui_popover_walk(levels[0].length, shadows);
  try {
    while (action !== p.DONE) {
      let answer = 0;
      if (action === p.ASCEND) {
        levels.pop();
      } else {
        const child = levels[levels.length - 1][rules.dui_popover_child()];
        if (action === p.LIMIT) {
          answer = Number(!!limited?.(child));
        } else {
          if (action === p.VISIT && predicate(child)) return child;
          const root =
            action === p.SHADOW
              ? ((child as Element & { _shadowRoot?: ShadowRoot })._shadowRoot ?? child.shadowRoot)
              : child;
          const children = root ? elementChildren(root) : [];
          answer = children.length;
          if (answer) levels.push(children);
        }
      }
      action = rules.dui_popover_visit(answer);
    }
    return null;
  } finally {
    rules.dui_popover_leave();
  }
}

export function descendantElements(
  root: Node,
  limited?: (candidate: Element) => boolean,
  shadows = false,
) {
  const output: Element[] = [];
  firstDescendantElement(
    root,
    (child) => {
      output.push(child);
      return false;
    },
    limited,
    shadows,
  );
  return output;
}
