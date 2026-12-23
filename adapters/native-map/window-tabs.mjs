// The tabs in the title bar of a window: the windows of its tab group, or the pages of a tab
// view controller that leaves its tabs to the toolbar.
import { isDeepStrictEqual } from "node:util";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The tab of a window. Without a title of its own it shows that of the window. */
function tabOf({ arguments: { title, tab } = {} }, isSelected) {
  const given = tab?.arguments ?? {};
  const label = given.attributedTitle ?? given.title ?? title ?? "";
  const slots = { label: [label], ...(given.accessoryView ? { accessory: [given.accessoryView] } : {}) };
  return { control: { kind: "tab-bar-item", variant: "window", ...(isSelected ? { state: ["selected"] } : {}) }, slots };
}

/** The bar with a tab for each window of the group, under the title bar and as wide. */
export function windowTabs(found, group, { rule }) {
  const { windows, selectedWindow, isTabBarVisible } = group?.arguments ?? {};
  if (!Array.isArray(windows) || !windows.every(isNode)) return false;
  if (isTabBarVisible === false) return;
  const content = windows.map((window) => tabOf(window, isDeepStrictEqual(window, selectedWindow)));
  (found.slots[rule.windowTabs] ??= []).push({ control: { kind: "tab-bar", variant: "window" }, content });
}

/** The content of a window. The pages of a controller with the style `toolbar` are items of
 * the window's bar, and the page that is chosen fills the window. */
export function hosted(found, controller, { rule: { hosted: rule } }) {
  if (!isNode(controller)) return false;
  const { [rule.style]: style, [rule.pages]: pages, [rule.selected]: at = 0 } = controller.arguments ?? {};
  if (controller.type !== rule.type || lastName(style) !== "toolbar") {
    found.children.push(controller);
    return;
  }
  if (!Array.isArray(pages) || !pages.every(isNode)) return false;
  const items = pages.map(({ arguments: { label, image } = {} }, index) => ({ type: rule.entry, arguments: { ...(label === undefined ? {} : { label }), ...(image === undefined ? {} : { image }), itemIdentifier: index } }));
  (found.slots.toolbar ??= []).push({ type: rule.bar, arguments: { items, selectedItemIdentifier: at } });
  const page = own(pages[at]?.arguments, "view") ?? own(pages[at]?.arguments, "viewController");
  if (page) found.children.push(page);
}
