// A page with a bar of tabs that shows one page at a time: the bar marks the tab and the page of
// that tab shows. The position is that of the controller, or the one the bar starts with.
// `tabPages` of rules/input/content names the classes and their arguments.
import { returned } from "./callback-results.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";

/** The page with the position of its controller in the bar, and only the view of that tab. The
 * code that makes the pages may have its result for each tab, or for the one on show. */
export function withCurrentTab(rules, node, nameOf) {
  const rule = own(rules, nameOf(node.type, rules ?? {}));
  if (!rule || !node.arguments) return node;
  const { [rule.controller]: controller, [rule.bar]: bar, [rule.pages]: pages, ...rest } = node.arguments;
  const held = isNode(controller) ? controller.arguments : undefined;
  const stated = rule.position.map((name) => own(held, name)).find((value) => value !== undefined);
  if (controller !== undefined && controller !== null && stated === undefined) return node;
  const current = stated ?? own(bar?.arguments, rule.current) ?? 0;
  const views = returned(pages);
  return {
    ...node,
    arguments: {
      ...rest,
      ...(bar !== undefined && { [rule.bar]: isNode(bar) ? { ...bar, arguments: { ...bar.arguments, [rule.current]: current } } : bar }),
      ...(pages !== undefined && { [rule.pages]: Array.isArray(views) && views.length > current ? { result: views[current] } : pages }),
    },
  };
}
