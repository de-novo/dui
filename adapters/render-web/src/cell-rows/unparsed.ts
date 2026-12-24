// Cell values whose CSS Chrome does not parse, each with the exact declaration it would
// take. Such a cell has no Chrome picture to prove it, so it is `no-official-renderer-proof`
// and a platform host proves it instead. The evidence is checked with every run of
// `check.js`: a Chrome that parses one of these declarations fails the run, and the cell
// returns to a table that proves it.

/** The CSS declaration of each cell value Chrome does not parse. */
const DECLARATIONS: [cell: string, property: string, value: string][] = [
  ...["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map(
    (corner): [string, string, string] => [
      `style.corner${corner}Shape=continuous`,
      `corner-${corner.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`).slice(1)}-shape`,
      "continuous",
    ],
  ),
  ...["2", "3", "4"].map((digits): [string, string, string] => [
    `style.combinedUprightText=digits ${digits}`,
    "text-combine-upright",
    `digits ${digits}`,
  ]),
  ...["alternate", "alternate over", "alternate under", "inter-character"].map(
    (value): [string, string, string] => [`style.rubyPosition=${value}`, "ruby-position", value],
  ),
  ...["Before", "After"].flatMap((side) =>
    ["avoid-region", "all", "always", "region"].map((value): [string, string, string] => [
      `style.break${side}=${value}`,
      `break-${side.toLowerCase()}`,
      value,
    ]),
  ),
  ["style.breakInside=avoid-region", "break-inside", "avoid-region"],
  // The model's strictness alone names no axis, and CSS takes a strictness only after one.
  ["style.scrollSnapType=mandatory", "scroll-snap-type", "mandatory"],
  ["style.scrollSnapType=proximity", "scroll-snap-type", "proximity"],
  // One axis auto with the other at its initial normal.
  ["style.offsetPositionX=auto", "offset-position", "auto normal"],
  ["style.offsetPositionY=auto", "offset-position", "normal auto"],
  ...["smooth", "high-quality"].map((value): [string, string, string] => [
    `style.imageSampling=${value}`,
    "image-rendering",
    value,
  ]),
  ...["ruby", "no-compress"].map((value): [string, string, string] => [
    `style.textJustify=${value}`,
    "text-justify",
    value,
  ]),
  ...["grow-shrink", "consistent", "per-line", "per-line-all"].map(
    (value): [string, string, string] => [`style.textFit=${value}`, "text-fit", value],
  ),
  ...[
    "text ideographic",
    "text ideographic-ink",
    "ideographic text",
    "ideographic ideographic",
    "ideographic ideographic-ink",
    "ideographic alphabetic",
    "ideographic-ink text",
    "ideographic-ink ideographic",
    "ideographic-ink ideographic-ink",
    "ideographic-ink alphabetic",
    "cap ideographic",
    "cap ideographic-ink",
    "ex ideographic",
    "ex ideographic-ink",
  ].map((value): [string, string, string] => [
    `style.textBoxEdge=${value}`,
    "text-box-edge",
    value,
  ]),
  ...["auto", "ideograph-alpha", "ideograph-numeric", "punctuation", "insert", "replace"].map(
    (value): [string, string, string] => [`style.textAutospace=${value}`, "text-autospace", value],
  ),
];

const byCell = new Map(DECLARATIONS.map(([cell, property, value]) => [cell, { property, value }]));

/** The CSS declaration Chrome does not parse for a cell, if the cell is one of these. */
export function unparsedDeclaration(cell: string): { property: string; value: string } | undefined {
  return byCell.get(cell);
}

/** Why a cell has no Chrome proof, if Chrome does not parse its value. */
export function unparsedReason(cell: string): string | undefined {
  const declaration = byCell.get(cell);
  return declaration
    ? `Chrome does not parse ${declaration.property}: ${declaration.value} (CSS.supports is false, checked with every run)`
    : undefined;
}

/**
 * The expression a page evaluates to list the declarations of `cells` Chrome parses: each
 * of them makes the run fail.
 */
export function parsedExpression(cells: string[]): string {
  const declarations = cells.flatMap((cell) => {
    const declaration = byCell.get(cell);
    return declaration ? [[cell, declaration.property, declaration.value]] : [];
  });
  return `${JSON.stringify(declarations)}.filter(([, property, value]) => CSS.supports(property, value)).map(([cell, property, value]) => cell + ": Chrome now parses " + property + ": " + value + ", so the cell can be proven")`;
}
