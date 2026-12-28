// The sheets on which iOS shows its own panels, from the pictures of a simulated iPhone.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { cross } from "../shapes.mjs";
import { apart, placed } from "./shared.mjs";

/// The corners of a sheet by the radius above and the one below: the continuous corners of iOS.
export const sheetCorners = (top, bottom) => ({
  borderTopLeftRadius: top, borderTopRightRadius: top, borderBottomLeftRadius: bottom, borderBottomRightRadius: bottom,
  cornerTopLeftShape: "continuous", cornerTopRightShape: "continuous", cornerBottomRightShape: "continuous", cornerBottomLeftShape: "continuous",
});

/// The radii of a sheet as wide as the screen: its own above, and that of the screen below. The
/// corners with these radii stay within a fifth of a point of the pictures.
export const SHEET = { above: 38, below: 62 };

/// A box with one such corner on every side.
export const bent = (radius) => sheetCorners(radius, radius);

/// The frame of a sheet that is as wide as the screen, from its place down to the lower edge. A
/// sheet that can be pulled lower goes on below the screen, so it has no lower corners there.
export const wide = (height, { goesOn = false } = {}) => ({ ...sheetCorners(SHEET.above, goesOn ? 0 : SHEET.below), position: "relative", direction: "column", width: "fill", height, overflow: "hidden" });

/// The light inside the edge of glass, which fades out within a point: the three pixels of it that
/// the picture gives as `<name>.0` to `<name>.2`.
export const rim = (facts, token, id, name = "rim") => [0, 1, 2].map((at) => `inset 0px 0px 0px ${round((at + 1) / 3)}px ${facts.color(`${token}${at}`, id, `${name}.${at}`)}`).join(", ");
/// The shadow of glass that floats over a sheet.
export const floats = (alpha) => `0px 8px 32px 0px #000000${alpha}`;

/// The words of a panel in the font that iOS writes them in. They stand as far apart as the font
/// says.
export const words = (style) => ({ fontSize: 17, lineHeight: 22, letterSpacing: 0, whiteSpace: "nowrap", ...style });

/// The upper part of a sheet: its title in the middle and a round button of glass that closes it.
/// `title` gives the words, or the slot that holds them.
export function sheetHeader(facts, id, token, title) {
  const side = 44;
  const box = { x: 342, y: 16 };
  const sign = facts.probe(id, "cross");
  apart(facts, "sheetInk", id, "words.title", "color");
  return {
    name: "header",
    source: "measured",
    style: { position: "relative", height: 71, shrink: 0 },
    parts: [
      { name: "title", style: { ...words({ fontWeight: 600 }), position: "absolute", left: 60, right: 60, top: 27.5, justifyContent: "center", color: "$sheetInk" }, ...title },
      {
        name: "close",
        style: { position: "absolute", right: 16, top: box.y, width: side, height: side, borderRadius: side / 2, background: facts.color(`${token}Close`, id, "close"), boxShadow: `${rim(facts, `${token}Rim`, id)}, ${floats("14")}` },
        parts: [{ ...placed(facts, "sheet-cross", sign, cross(sign, "drawn"), box), style: { ...placed(facts, "sheet-cross", sign, null, box).style, color: facts.color(`${token}Cross`, id, "cross", "color") } }],
      },
    ],
  };
}
