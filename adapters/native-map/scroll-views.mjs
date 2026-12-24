// The scrollers of an `NSScrollView`. Measured on macOS 26.5 with contents of several sizes: a
// scroller of the style `legacy` takes room beside the content, also when nothing scrolls, unless
// the view hides it then; one of the style `overlay` is not drawn while nothing moves.
import { Missing } from "./missing-fact.mjs";
import { beside } from "./overlays.mjs";

/** The thickness of a legacy scroller of the regular size, `NSScroller.scrollerWidth(for:scrollerStyle:)`. */
const THICK = 17;
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The width and height in a `frame` of two or four numbers. */
function sizeOf(frame, what) {
  const size = Array.isArray(frame) ? frame.slice(-2) : [frame?.width, frame?.height];
  if (!size.every(Number.isFinite)) throw new Missing(`The size of ${what} is not known, which decides how much of it the scrollers show`);
  return size;
}

/** Which scrollers stand beside a content, `[down, across]`: each takes room from the other's length. */
function shownBars([width, height], [wide, high], { down, across, hides }) {
  if (!hides) return [down, across];
  let bars = [down && high > height, across && wide > width];
  bars = [down && high > height - (bars[1] ? THICK : 0), across && wide > width - (bars[0] ? THICK : 0)];
  return bars;
}

/** A scroller along a room of `length` points for a content of `whole` points. */
function scroller(length, whole, { knobStyle, across }) {
  const scrolls = whole > length;
  const share = scrolls ? { knobProportion: length / whole, doubleValue: 0 } : { isEnabled: false };
  return { type: "AppKit.NSScroller", arguments: { scrollerStyle: ".legacy", ...share, ...(knobStyle ? { knobStyle } : {}), ...(across ? { isAcross: true } : {}) } };
}

export const scrollViewActions = {
  /** Whether a scroll view shows its scroll bars. The rule names the two arguments of a configuration. */
  indicators(found, config, { rule }) {
    const { [rule.indicators[0]]: down = true, [rule.indicators[1]]: across = true, ...others } = config?.arguments ?? {};
    if (Object.keys(others).length || ![down, across].every((one) => typeof one === "boolean")) return false;
    if (down !== across) throw new Missing("The model hides both scroll bars of a view or none");
    found.style.push(["scrollbarWidth", down ? "auto" : "none"]);
  },

  /** The scrollers beside the document. The rule names the arguments that say which there are. */
  scrollers(found, style, { rule, given }) {
    const name = lastName(style);
    if (name === "overlay") return;
    if (name !== "legacy") return false;
    const names = Object.entries(rule.scrollers).map(([as, argument]) => [as, given[argument]]);
    const { down = false, across = false, hides = false, knobStyle, frame, document } = Object.fromEntries(names);
    if (!down && !across) return;
    const [view, whole] = [sizeOf(frame, "the scroll view"), sizeOf(document?.arguments?.frame, "the document")];
    const [isDown, isAcross] = shownBars(view, whole, { down, across, hides });
    const [width, height] = [view[0] - (isDown ? THICK : 0), view[1] - (isAcross ? THICK : 0)];
    const shown = found.children.length === 1 ? found.children[0] : { type: "content", children: found.children };
    const side = (inner, bar, edge) => beside(inner, bar, { edge, alignment: "fill", gap: 0 });
    let inner = shown;
    if (isDown) inner = side(inner, [scroller(height, whole[1], { knobStyle })], "trailing");
    // The corner where the two meet stays empty.
    if (isAcross) {
      const bar = scroller(width, whole[0], { knobStyle, across: true });
      const corner = { type: "corner", declares: [["width", THICK]], children: [] };
      inner = side(inner, [isDown ? side(bar, [corner], "trailing") : bar], "bottom");
    }
    if (inner !== shown) found.children = [inner];
  },
};
