/** The CSS `[property, value]` Chrome does not parse for a cell (`unproven-cells.json`). */
export type UnparsedDeclarations = Record<string, [property: string, value: string]>;

/**
 * The expression a page evaluates to list the declarations of `cells` Chrome parses: each
 * of them makes the run fail.
 */
export function parsedExpression(cells: string[], unparsed: UnparsedDeclarations): string {
  const declarations = cells.flatMap((cell) => (unparsed[cell] ? [[cell, ...unparsed[cell]]] : []));
  return `${JSON.stringify(declarations)}.filter(([, property, value]) => CSS.supports(property, value)).map(([cell, property, value]) => cell + ": Chrome now parses " + property + ": " + value + ", so the cell can be proven")`;
}
