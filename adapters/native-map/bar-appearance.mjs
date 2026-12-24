// What an application gives the ground of a navigation bar of iOS: a color or a picture behind it, a
// line or a picture under it, and a picture for the arrow that goes back.
//
// `UIBarAppearance` holds them. The appearance of the item is stronger than the one of the bar, and a
// page at its top shows the one for the scroll edge.
// https://developer.apple.com/documentation/uikit/uinavigationbar/scrolledgeappearance
//
// Measured on an iPhone (iOS 26, ios-panels-host/Bars.swift): the toolbar and the tab bar draw none of
// this, and a navigation bar has no line unless the application asks for one. A tab bar takes the
// style of its items from its appearance.
import { groundView } from "./grounds.mjs";

const AT_TOP = "scrollEdgeAppearance";
const OF_BAR = [AT_TOP, "standardAppearance"];
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const named = (values) => Object.fromEntries(Object.entries(values).filter(([, value]) => value !== undefined && value !== null));
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

const FULL = [["width", "100%"], ["height", "100%"]];
// How a picture fills the bar (`backgroundImageContentMode`). iOS stretches it unless told otherwise.
const FITS = { scaleToFill: "fill", scaleAspectFill: "cover", scaleAspectFit: "contain" };
const picture = (image, declares) => ({ type: "UIKit.UIImageView", arguments: { image }, declares });

/** A picture that is as wide as its place and keeps its own height, moved down by `offset`. `undefined`
 * when the application's image does not say its size. */
export function stretchedPicture(image, offset) {
  const { size, ...named } = image?.arguments ?? {};
  if (!Number.isFinite(size?.height)) return;
  return picture({ ...image, arguments: named }, [["width", "100%"], ["height", size.height], ["replacedContentFit", "fill"], ...(offset ? [["position", "relative"], ["top", offset]] : [])]);
}

/** A picture at the size that the application's image says, when it says one. */
export function ownPicture(image) {
  const { size, ...named } = image?.arguments ?? {};
  if (!(Number.isFinite(size?.width) && Number.isFinite(size?.height))) return image;
  return picture({ ...image, arguments: named }, [["width", size.width], ["height", size.height]]);
}

/** The picture behind the bar. `undefined` when it does not fill the bar. */
function backdrop(image, mode = "scaleToFill") {
  const fit = Object.hasOwn(FITS, lastName(mode)) ? FITS[lastName(mode)] : undefined;
  return fit && picture(image, [...FULL, ["replacedContentFit", fit]]);
}
const given = (value) => value !== undefined && value !== null;
const slot = (view) => (view ? [view] : undefined);

/** The appearances that a bar gives the item it shows, which says so itself when it has its own. */
export const appearancesOf = (bar = {}) => named(Object.fromEntries(OF_BAR.map((name) => [name, bar[name]])));

/** The appearance of a bar over a page at its top. Without one for that place UIKit takes the
 * standard one and leaves its ground out. */
function shownAppearance(values) {
  if (isNode(values[AT_TOP])) return values[AT_TOP].arguments ?? {};
  const { backIndicatorImage, buttonAppearance } = values.standardAppearance?.arguments ?? {};
  return named({ backIndicatorImage, buttonAppearance });
}

/** What an opaque bar draws by itself: its own ground, and a line unless the application takes it
 * away or gives another one. */
function opaqueNumbers({ isOpaque, shadowColor, shadowImage }) {
  if (isOpaque !== true) return {};
  return { opaque: 1, ...(shadowColor === undefined && !given(shadowImage) ? { line: 1 } : {}) };
}

/** The slots and the numbers of the ground, the picture in place of the arrow (`arrow`) and the image
 * behind each button (`behindButtons`). A picture hides the color,
 * and a picture under the bar hides the line. `unread` names what the bar cannot show. */
export function barGround(values) {
  const { backgroundColor, backgroundImage, backgroundImageContentMode, shadowColor, shadowImage, isOpaque, backIndicatorImage, buttonAppearance, ...others } = shownAppearance(values);
  const under = given(shadowImage) ? stretchedPicture(shadowImage) : undefined;
  const behind = given(backgroundImage) ? backdrop(backgroundImage, backgroundImageContentMode) : given(backgroundColor) && groundView(backgroundColor);
  return {
    slots: named({
      background: slot(behind),
      line: given(shadowImage) || !given(shadowColor) ? undefined : slot(groundView(shadowColor)),
      shadow: slot(under),
    }),
    numbers: opaqueNumbers({ isOpaque, shadowColor, shadowImage }),
    behindButtons: buttonAppearance?.arguments?.normal?.arguments?.backgroundImage,
    arrow: given(backIndicatorImage) ? picture(backIndicatorImage, []) : undefined,
    unread: [...(given(backgroundImage) && !behind ? ["backgroundImageContentMode"] : []), ...(given(shadowImage) && !under ? ["shadowImage"] : []), ...Object.keys(others)],
  };
}

const ITEM_STYLES = { inline: "inline-items", compactInline: "compact-items" };

/** The number of a tab bar whose items have another style than the usual one under each other. */
export function tabItemNumbers(bar = {}) {
  const [appearance] = OF_BAR.map((name) => bar[name]).filter(isNode);
  const style = lastName(appearance?.arguments?.stackedLayoutAppearance?.arguments?.style);
  return Object.hasOwn(ITEM_STYLES, style ?? "") ? { [ITEM_STYLES[style]]: 1 } : {};
}
