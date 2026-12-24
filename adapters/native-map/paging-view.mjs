// The paging view of SwiftUI: views of one length beside or under each other, of which one is at the
// start. Measured on macOS 26.5: a page is as long as `size`, or as the view less the `margin` at
// both ends. The view starts with the page that is shown after the margin, and ends with the content.
// A view that does not fill its page stands in its middle.
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

const ACROSS = { direction: "row", length: "width", overflow: ["overflowX", "overflowY"], paddings: ["paddingStart", "paddingEnd"], start: "scrollPaddingLeft" };
const DOWN = { direction: "column", length: "height", overflow: ["overflowY", "overflowX"], paddings: ["paddingTop", "paddingBottom"], start: "scrollPaddingTop" };

export const pagingActions = {
  /** The pages of the view. The rule names the arguments that say how they are laid out. */
  paging(found, views, { rule, given }) {
    const { size, margin = 0, spacing = 0, direction = given[rule.direction] } = given[rule.config]?.arguments ?? {};
    if (!Array.isArray(views) || !views.every(isNode)) return false;
    const way = lastName(direction) === "vertical" ? DOWN : ACROSS;
    const shown = given[rule.page];
    if (shown !== undefined && !views[shown]) return false;
    const [scrolled, cut] = way.overflow;
    found.style.push(["display", "flex"], ["direction", way.direction], ["alignItems", "stretch"], [scrolled, "scroll"], [cut, "hidden"], ["scrollbarWidth", "none"]);
    if (spacing) found.style.push(["gap", spacing]);
    if (margin) found.style.push(...way.paddings.map((side) => [side, margin]), [way.start, { kind: "length", value: margin, unit: "px" }]);
    const page = [["display", "flex"], ["shrink", 0], [way.length, size ?? "100%"], ["alignItems", "center"], ["justifyContent", "center"]];
    const first = [["initialScrollTarget", "nearest"], ["scrollSnapAlign", "start start"]];
    found.children.push(...views.map((view, at) => ({ type: "page", declares: at && at === shown ? [...page, ...first] : page, children: [view] })));
  },
};
