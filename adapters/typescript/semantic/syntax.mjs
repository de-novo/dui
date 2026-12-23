// Questions the syntax tree answers alone.
import { ast, NodeFlags, SyntaxKind } from "./compiler.mjs";
import { clampPosition } from "./text.mjs";

export function nodeStart(sf, node) {
  const pos = clampPosition(node.pos, sf.text.length);
  if (typeof ast.skipTrivia === "function") {
    return clampPosition(ast.skipTrivia(sf.text, pos), sf.text.length);
  }
  return pos;
}

export function hasDeclareModifier(node) {
  if (!Array.isArray(node.modifiers)) return false;
  return node.modifiers.some((modifier) => modifier.kind === SyntaxKind.DeclareKeyword);
}

/** Calls `visit` for a node and everything below it, parents first. */
export function forEachNode(node, visit) {
  visit(node);
  if (typeof node.forEachChild === "function") {
    node.forEachChild((child) => {
      forEachNode(child, visit);
    });
  }
}

export function isConstList(list) {
  return (
    list?.kind === SyntaxKind.VariableDeclarationList &&
    NodeFlags?.Const !== undefined &&
    (list.flags & NodeFlags.Const) !== 0
  );
}

export function isConstIdentifierDeclaration(declaration) {
  return Boolean(
    declaration?.kind === SyntaxKind.VariableDeclaration &&
      declaration.name?.kind === SyntaxKind.Identifier &&
      declaration.initializer &&
      isConstList(declaration.parent),
  );
}

/** `x as T`, `<T>x` and `x satisfies T`. */
export function isAssertion(node) {
  return (
    node?.kind === SyntaxKind.AsExpression ||
    node?.kind === SyntaxKind.TypeAssertionExpression ||
    node?.kind === SyntaxKind.SatisfiesExpression
  );
}

/** The expression inside parentheses, `!`, `as` and `satisfies`. */
export function unwrapExpression(expr) {
  let current = expr;
  while (
    current &&
    (current.kind === SyntaxKind.ParenthesizedExpression ||
      current.kind === SyntaxKind.AsExpression ||
      current.kind === SyntaxKind.SatisfiesExpression ||
      current.kind === SyntaxKind.NonNullExpression)
  ) {
    current = current.expression;
  }
  return current;
}

export function enclosingFunctionFor(node) {
  let fn = node?.parent;
  while (
    fn &&
    ![
      SyntaxKind.FunctionDeclaration,
      SyntaxKind.ArrowFunction,
      SyntaxKind.FunctionExpression,
      SyntaxKind.MethodDeclaration,
    ].includes(fn.kind)
  ) {
    fn = fn.parent;
  }
  return fn;
}

export function propertyAccessNamed(node, name) {
  return node?.kind === SyntaxKind.PropertyAccessExpression && node.name?.text === name;
}

export function declarationNode(declaration) {
  try {
    return typeof declaration?.resolve === "function" ? declaration.resolve() : declaration;
  } catch {
    return undefined;
  }
}
