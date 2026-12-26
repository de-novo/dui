// What a person changed about the tabs of an application, `TabViewCustomization` of SwiftUI. A
// hidden tab leaves the sidebar; the bar of tabs keeps it (measured on macOS 26.5 and with Mac
// Catalyst).
import { plan } from "./control-resolution.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

// Send visibility constants and the presence of unrecognized settings.
// Customization nodes can contain SDK handles unrelated to their visibility.
function visibility({ arguments: args = {} }) {
  const { tab = {}, sidebarVisibility = {}, ...others } = args;
  if (Object.keys(others).length) return;
  const names = Object.entries(tab).map(([id, { arguments: { sidebarVisibility: mode, ...more } = {} }]) =>
    [id, { arguments: { sidebarVisibility: Object.keys(more).length ? null : mode } }]);
  return plan("visibility", { tab: Object.fromEntries(names), sidebarVisibility });
}

/** The pages with a row in the sidebar, also those in a group. What a person chose is stronger
 * than what the application begins with. `undefined` when the customization says something that
 * is not known. */
export function pagesInSidebar(pages, given, { groups = [], group, sidebar: { customized, unlisted = {} } }) {
  const customization = own(given, customized?.by);
  const visible = customization ? visibility(customization) : {};
  const isSeen = ({ arguments: said }) => {
    const id = own(said, customized?.id);
    return plan("listed", { visible: typeof id === "string" ? own(visible, id) : undefined,
      value: own(said, unlisted.by), placed: !!unlisted.in, place: own(said, unlisted.in) });
  };
  const seen = (some) =>
    some.filter(isSeen).map((page) => (groups.includes(page.type) && Array.isArray(page.arguments?.[group]) ? { ...page, arguments: { ...page.arguments, [group]: seen(page.arguments[group]) } } : page));
  return visible && seen(pages);
}
