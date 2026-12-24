// The bars of a window that fills the screen. The SDK says (NSTitlebarAccessoryViewController.h): a
// view under the title bar is cut to its `fullScreenMinHeight` while the menu bar is hidden, which
// is 0 unless the application changes it, and shows whole with the menu bar. The view of a toolbar
// for such a window has a smallest and a largest height of its own. SwiftUI hides the whole toolbar
// until the pointer is at the top of the screen when the application asks for `onHover`.
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const listOf = (value) => (value === undefined || value === null ? [] : [value].flat());

/** A view cut to a height that it keeps itself. */
const cut = (view, height) => ({ type: "bar", declares: [["maxHeight", height], ["overflowY", "hidden"]], children: [view] });
const cutTo = (views, height) => {
  if (height === undefined) return views;
  return height > 0 ? views.map((view) => cut(view, height)) : [];
};

/** The views under the title bar of a window that fills the screen: those of the toolbar, then the
 * ones of the window. */
export function belowInFullScreen(accessories, toolbars, hasMenuBar) {
  const kept = toolbars.flatMap(({ arguments: { fullScreenAccessoryView, fullScreenAccessoryViewMinHeight: least, fullScreenAccessoryViewMaxHeight: most } = {} }) => cutTo(listOf(fullScreenAccessoryView), hasMenuBar ? most : least));
  return [...kept, ...accessories.flatMap((item) => cutTo([item], hasMenuBar ? undefined : (item.arguments?.fullScreenMinHeight ?? 0)))];
}

/** Whether a page shows no toolbar: the window fills the screen, and the pointer is not at its top. */
export const hidesToolbar = ({ isFullScreen, isMenuBarVisible, fullScreenVisibility }) => isFullScreen === true && isMenuBarVisible !== true && lastName(fullScreenVisibility) === "onHover";
