// Where a page of SwiftUI shows its search field, from the `placement` of `searchable`. The bar
// has a usual place for it; the middle of the bar is another. A placement that no bar here has,
// such as the sidebar, stays on the field, which reports it.
const wordOf = (value) => (typeof value === "string" ? value : value?.type)?.split("(")[0].split(".").at(-1);
const USUAL = new Set(["automatic", "navigationBarDrawer"]);

const isField = (item) => ["UISearchBar", "NSSearchField"].includes(wordOf(item?.type));

/** The items without the search field that belongs in the middle, and that field. `usual` has the
 * other placements that mean the usual place on this platform. */
export function searchApart(items, usual = []) {
  const placeOf = (item) => (isField(item) ? wordOf(item.arguments?.placement) : undefined);
  const known = (item) => {
    const { placement: _read, ...given } = item.arguments;
    return { ...item, arguments: given };
  };
  const isMiddle = (item) => placeOf(item) === "toolbarPrincipal";
  const isUsual = (item) => USUAL.has(placeOf(item)) || usual.includes(placeOf(item));
  return { center: items.filter(isMiddle).map(known), others: items.filter((item) => !isMiddle(item)).map((item) => (isUsual(item) ? known(item) : item)) };
}
