// The sheets on which iOS shows its own panels, from the pictures of a simulated iPhone.

/// The corners of a sheet: `top` and `bottom` give the radius and how slowly the edge bends, as
/// the exponent of a superellipse (2 to the power of it). These stay within half a point of the
/// pictures.
export const sheetCorners = (top, bottom) => ({
  borderTopLeftRadius: top.radius, borderTopRightRadius: top.radius, borderBottomLeftRadius: bottom.radius, borderBottomRightRadius: bottom.radius,
  cornerTopLeftShape: top.bend, cornerTopRightShape: top.bend, cornerBottomRightShape: bottom.bend, cornerBottomLeftShape: bottom.bend,
});

/// A box with one such corner on every side.
export const bent = (radius, bend) => sheetCorners({ radius, bend }, { radius, bend });

/// The frame of a sheet that is as wide as the screen and as high as iOS lets it be.
export const WIDE = { ...sheetCorners({ radius: 52.5, bend: 1.57 }, { radius: 77.5, bend: 1.38 }), position: "relative", direction: "column", width: "fill", height: 802, overflow: "hidden" };
