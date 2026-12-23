// Cells of the tables in this folder that Chrome paints differently from their reference,
// each group with the reason. `generate` records them as `assertion-failed`; `check`
// confirms that they still fail. A cell leaves this list when the adapter learns to draw it.

type Finding = { why: string; cells: RegExp };

export const FINDINGS: Finding[] = [
  {
    why: "the adapter draws only the published Material elevation levels in px or dp, and reports the rest",
    cells: /^style\.elevation=(length:(?!px$|dp$)|clamp$)/,
  },
  {
    why: "Chrome draws an outer end inset of 30% and 60% alike: the percentage is of the crossing gap, which an outer end does not have",
    cells: /^style\.(column|row)DividerInsetCap(Start|End)=length:percent$/,
  },
  {
    why: "Chrome does not parse text-autospace: auto (CSS Text 4), so the target keeps the initial normal",
    cells: /^style\.textAutospace=auto$/,
  },
  {
    why: "Chrome parses text-autospace only as normal or no-autospace, so the adapter reports the spacing kinds and the insert or replace of CSS Text 4",
    cells: /^style\.textAutospace=(ideograph-alpha|ideograph-numeric|punctuation|insert|replace)$/,
  },
  {
    why: "Chrome does not parse break-before and break-after: all, always, region or avoid-region (CSS Fragmentation 3 and 4), so the adapter reports them and breaks as auto does",
    cells: /^style\.break(Before|After)=(all|always|region|avoid-region)$/,
  },
  {
    why: "Chrome does not parse break-inside: avoid-region (CSS Fragmentation 3), so the adapter reports it and breaks the column as auto does",
    cells: /^style\.breakInside=avoid-region$/,
  },
  {
    why: "CSS offset-position has auto only for both axes, and the other axis keeps its initial normal, so the adapter reports the axis",
    cells: /^style\.offsetPosition[XY]=auto$/,
  },
  {
    why: "CSS text-fit takes its limit only as a percentage of the font size, so the adapter reports any other length",
    cells: /^style\.textFit(Minimum|Maximum)Size=(length:(?!percent$|em$)|clamp$)/,
  },
  {
    why: "Chrome raises a superscript by the font's OpenType MATH table, and no font the fixtures can rely on has one, so math-shift compact draws as normal",
    cells: /^style\.mathShift=(?!unresolved$)/,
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
    why: "CSS corner-shape has no continuous-curvature corner, only superellipses and their named shapes, so the adapter reports it",
    cells: /^style\.corner(TopLeft|TopRight|BottomRight|BottomLeft)Shape=continuous$/,
  },
  {
    why: "Chrome parses text-combine-upright only as none or all, so the adapter reports digits (CSS Writing Modes 4)",
    cells: /^style\.combinedUprightText=digits( \d)?$/,
  },
  {
    why: "Chrome parses ruby-position only as over or under, so the adapter reports alternate and inter-character",
    cells: /^style\.rubyPosition=(alternate( over| under)?|inter-character)$/,
  },
  {
    why: "CSS scroll-snap-type takes a strictness only after an axis, and the model's strictness alone names none, so the adapter reports it",
    cells: /^style\.scrollSnapType=(mandatory|proximity)$/,
  },
  {
    why: "Chrome does not parse image-rendering: smooth or high-quality (CSS Images 3), so the adapter reports them",
    cells: /^style\.imageSampling=(smooth|high-quality)$/,
  },
  {
    why: "Chrome parses image-orientation only as from-image or none, so the adapter reports a quarter turn or a flip",
    cells: /^style\.imageOrientation=(flip-)?(rotate-(90|180|270)|flip)$/,
  },
  {
    why: "Chrome does not parse text-justify: ruby or no-compress (CSS Text 4), so the adapter reports them",
    cells: /^style\.textJustify=(ruby|no-compress)$/,
  },
  {
    why: "Chrome does not parse the ideographic edges of text-box-edge (CSS Inline 3), so the adapter reports them",
    cells: /^style\.textBoxEdge=.*ideographic/,
  },
  {
    why: "Chrome parses text-fit only as grow or shrink with a limit, and CSS has no grow-shrink and no line-fitting kind alone, so the adapter reports them",
    cells: /^style\.textFit=(grow-shrink|consistent|per-line|per-line-all)$/,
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
  {
    why: "CSS border widths, blur() and box-shadow lengths take no percentage, so the adapter reports a width, a backdrop blur or a shadow length in percent",
    cells:
      /^style\.(border(Top|Right|Bottom|Left)Width|backdropBlur|shadow(X|Y|Blur|Spread))=length:percent$/,
  },
];

/** Why a cell is a finding, or `undefined` when it is not one. */
export function findingReason(cell: string): string | undefined {
  return FINDINGS.find((finding) => finding.cells.test(cell))?.why;
}
