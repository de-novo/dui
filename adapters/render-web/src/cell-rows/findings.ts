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
    why: "Chrome does not parse break-before and break-after: all or avoid-region (CSS Fragmentation 3), so the adapter reports them and breaks as auto does",
    cells: /^style\.break(Before|After)=(all|avoid-region)$/,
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
];

/** Why a cell is a finding, or `undefined` when it is not one. */
export function findingReason(cell: string): string | undefined {
  return FINDINGS.find((finding) => finding.cells.test(cell))?.why;
}
