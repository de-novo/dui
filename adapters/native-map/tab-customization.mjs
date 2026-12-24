// What a person changed about the tabs of an application, `TabViewCustomization` of SwiftUI. A
// hidden tab leaves the sidebar; the bar of tabs keeps it (measured on macOS 26.5 and with Mac
// Catalyst).
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const SEEN = { hidden: false, visible: true, automatic: true };

/** Which tabs of a customization show, by their id: said for each tab (`tab`), or in one list
 * (`sidebarVisibility`). `undefined` for a change that is not known. */
function visibleTabs({ arguments: { tab = {}, sidebarVisibility = {}, ...others } = {} }) {
  const said = Object.entries(tab).map(([id, { arguments: { sidebarVisibility: seen = "automatic", ...more } = {} }]) => [id, Object.keys(more).length ? undefined : seen]);
  const all = [...said, ...Object.entries(sidebarVisibility)].map(([id, seen]) => [id, own(SEEN, lastName(seen))]);
  return Object.keys(others).length || all.some(([, seen]) => seen === undefined) ? undefined : new Map(all);
}

/** Whether the application lists a tab in the sidebar before a person changes anything. */
function isListed(said, { by, in: place }) {
  const value = own(said, by);
  const where = place ? lastName(own(said, place) ?? "automatic") : undefined;
  return value === true || (lastName(value) === "hidden" && ["sidebar", "automatic"].includes(where)) ? false : true;
}

/** The pages with a row in the sidebar, also those in a group. What a person chose is stronger
 * than what the application begins with. `undefined` when the customization says something that
 * is not known. */
export function pagesInSidebar(pages, given, { groups = [], group, sidebar: { customized, unlisted = {} } }) {
  const customization = own(given, customized?.by);
  const visible = customization ? visibleTabs(customization) : new Map();
  const isSeen = ({ arguments: said }) => visible?.get(own(said, customized?.id)) ?? isListed(said, unlisted);
  const seen = (some) =>
    some.filter(isSeen).map((page) => (groups.includes(page.type) && Array.isArray(page.arguments?.[group]) ? { ...page, arguments: { ...page.arguments, [group]: seen(page.arguments[group]) } } : page));
  return visible && seen(pages);
}
