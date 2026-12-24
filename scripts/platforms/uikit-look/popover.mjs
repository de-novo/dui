// The popover of UIKit, a bubble next to the view it belongs to. On an iPhone it is one only when the
// application asks for it (`adaptivePresentationStyle`); without that it is a sheet.
import { chosen } from "./shared.mjs";
import { CORNER, glass, POINTS, pointer, WIDE_SHADOW } from "./bubble.mjs";
import { bent, rim } from "./sheets.mjs";

/// The side of the bubble at which its arrow stands, by the place of the bubble beside the view: over
/// it without a variant.
const ARROWS = { "": "bottom", below: "top", left: "right", right: "left" };
/// The model has the room beside a box by reading direction only, so the sides are those of a page
/// that is read from left to right.
const EDGE = { bottom: "marginBottom", top: "marginTop", left: "marginStart", right: "marginEnd" };
const PLACES = Object.keys(ARROWS).filter(Boolean);
/// A bubble that may have no arrow on any side lies over the view.
const BARE = "variant:bare";

export function popover(facts) {
  const surface = glass(facts);
  const fill = chosen("background", surface);
  const arrows = Object.entries(ARROWS).map(([place, side]) => ({ ...pointer(facts, side, fill), only: [place ? `variant:${place}` : `!variant:${[...PLACES, "bare"].join("|")}`, "!slot:background"] }));
  return {
    source: "popover",
    plain: ["above"],
    open: [
      { what: "Where along its side the arrow stands follows the view it points at; it is drawn in the middle" },
      { if: ["variant:left|right"], what: "On a page read from right to left the room for the arrow stands on the other side of the bubble" },
      { if: [BARE], what: "How the glass blurs the view under it" },
    ],
    root: {
      name: "popover",
      source: "measured",
      // The arrow stands between the bubble and the view.
      style: { position: "relative", direction: "column", color: "$label", [EDGE.bottom]: POINTS, ...bent(CORNER), background: surface, boxShadow: `${rim(facts, "popoverRim", "popover")}, ${WIDE_SHADOW}` },
      when: [
        ...PLACES.map((place) => ({ if: [`variant:${place}`], style: { [EDGE.bottom]: 0, [EDGE[ARROWS[place]]]: POINTS } })),
        { if: [BARE], style: { [EDGE.bottom]: 0 } },
        // A color of the application covers the light inside the edge.
        { if: ["styled:background"], style: { boxShadow: WIDE_SHADOW } },
        // The background view of an application draws all of the bubble.
        { if: ["slot:background"], style: { background: "#00000000", boxShadow: "none" } },
      ],
      parts: [
        ...arrows,
        { name: "background", only: ["slot:background"], style: { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 }, slot: "background" },
        { name: "content", style: { position: "relative", direction: "column", grow: 1, ...bent(CORNER), overflow: "hidden" }, slot: "content" },
      ],
    },
  };
}
