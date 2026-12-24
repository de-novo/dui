// The bar of tabs at the bottom of a Flutter app (`BottomNavigationBar`): the kind of bar that its
// items make, and how it lies in a window that is wider than high. In an upright window every
// layout is the same.
//
// https://api.flutter.dev/flutter/material/BottomNavigationBarLandscapeLayout.html
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const SHIFTING_FROM = 4;

export const barOfTabsActions = {
  /** The items, and the kind of bar that their number makes of it unless the app names one: from
   * four on it is `shifting`, which hides the texts of the items that are not chosen.
   * https://api.flutter.dev/flutter/material/BottomNavigationBar/type.html */
  tabItems(found, value, { given }) {
    if (!Array.isArray(value)) return false;
    (found.slots.content ??= []).push(...value);
    const isShifting =
      given.type == null ? value.length >= SHIFTING_FROM : lastName(given.type) === "shifting";
    if (isShifting) found.numbers.shifting = 1;
    if (!(given.showUnselectedLabels ?? !isShifting)) found.numbers["without-other-labels"] = 1;
  },
  /** `centered` makes the items as wide as the window is high, `linear` puts each text beside
   * its icon. */
  lying(found, value, { given }) {
    const layout = lastName(value);
    if (layout === "spread" || value === null) return;
    const window = lastName(given.orientation);
    if (window === "portrait") return;
    if (window !== "landscape") return false;
    if (layout === "linear") found.numbers["in-line"] = 1;
    else if (layout === "centered" && Number.isFinite(given.windowHeight))
      found.numbers.widest = given.windowHeight;
    else return false;
  },
};
