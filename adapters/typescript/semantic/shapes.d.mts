type Shape = { kind: string; [key: string]: unknown };
export function describeType(
  checker: unknown,
  type: unknown,
  depth: number,
  at: unknown,
  path: Set<unknown>,
): Shape;
export function shapeFromType(checker: unknown, type: unknown, at: unknown): Shape | undefined;
export function isNullishExpression(checker: unknown, node: unknown): boolean;
