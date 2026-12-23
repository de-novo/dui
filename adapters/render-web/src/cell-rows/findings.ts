// Cells of the tables in this folder that Chrome paints differently from their reference,
// each group with the reason. `generate` records them as `assertion-failed`; `check`
// confirms that they still fail. A cell leaves this list when the adapter learns to draw it.

type Finding = { why: string; cells: RegExp };

export const FINDINGS: Finding[] = [
  {
    why: "the font-metric and screen units have no length fixed in the scene, so the cell's amount lands on no published Material level, and the adapter reports a height between levels",
    cells: /^style\.elevation=(length:(?!px$|dp$|sp$|pt$|rem$|em$|percent$)|clamp$)/,
  },
  {
    why: "Chrome draws an outer end inset of 30% and 60% alike: the percentage is of the crossing gap, which an outer end does not have",
    cells: /^style\.(column|row)DividerInsetCap(Start|End)=length:percent$/,
  },
  {
    why: "a normal strut line height with a leading in font sizes has no CSS line height, which takes normal only with the font's own leading, so the adapter reports it",
    cells: /^style\.lineStrutLineHeight=normal$/,
  },
  {
    why: "CSS mix-blend-mode has no Porter-Duff compositing and Chrome parses no plus-darker, so the adapter reports these blend modes",
    cells:
      /^style\.blendMode=(plus-darker|plus|modulate|clear|source|destination|(source|destination)-(in|out|atop|over)|xor)$/,
  },
  {
    why: "Chrome parses image-orientation only as from-image or none, so the adapter reports a quarter turn or a flip",
    cells: /^style\.imageOrientation=(flip-)?(rotate-(90|180|270)|flip)$/,
  },
  {
    why: "CSS has no shadow of a light source, whose band fades by a falloff of its own rather than a blur, so the reference cannot draw a window or overhead light",
    cells: /^style\.elevationLight=(window|overhead)$/,
  },
  {
    why: "CSS puts the leading evenly around the text and the reference can put it all above or below, but no CSS construction splits it in the ratio of the font's ascent to its descent",
    cells: /^style\.(leadingDistribution|lineStrutLeadingDistribution)=proportional$/,
  },
  {
    why: "a strut height in font sizes with the font's own leading has no CSS line height, which cannot add that leading to it, so the adapter reports it",
    cells: /^style\.lineStrutLeading=font$/,
  },
];

/** Why a cell is a finding, or `undefined` when it is not one. */
export function findingReason(cell: string): string | undefined {
  return FINDINGS.find((finding) => finding.cells.test(cell))?.why;
}
