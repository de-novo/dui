// How a value moves through a file unchanged, and what the place it reaches says about its type.
import { SyntaxKind, TypeFlags } from "./compiler.mjs";
import { symbolAt, symbolKey } from "./default-library.mjs";
import {
  describeType,
  isBareStorageStringShape,
  isNullishExpression,
  shapeFromType,
  shapeFromTypeNode,
  shapeProofEvidence,
} from "./shapes.mjs";
import { enclosingFunctionFor, isAssertion, isConstIdentifierDeclaration } from "./syntax.mjs";

function isTransparentAssertionNode(checker, node, allowBareStringAssertion) {
  if (!isAssertion(node)) return false;
  const shape =
    shapeFromTypeNode(checker, node.type) ?? shapeFromType(checker, checker.getTypeAtLocation(node), node);
  if (!shape || shape.kind === "unknown") return true;
  return allowBareStringAssertion && isBareStorageStringShape(shape);
}

export function unwrapValueSource(checker, node, allowBareStringAssertion = false) {
  let current = node;
  let depth = 0;
  while (current && depth < 8) {
    if (
      current.kind === SyntaxKind.ParenthesizedExpression ||
      current.kind === SyntaxKind.NonNullExpression
    ) {
      current = current.expression;
      depth += 1;
      continue;
    }
    if (isTransparentAssertionNode(checker, current, allowBareStringAssertion)) {
      current = current.expression;
      depth += 1;
      continue;
    }
    if (
      current.kind === SyntaxKind.BinaryExpression &&
      (current.operatorToken?.kind === SyntaxKind.QuestionQuestionToken ||
        current.operatorToken?.kind === SyntaxKind.BarBarToken)
    ) {
      current = current.left;
      depth += 1;
      continue;
    }
    if (current.kind === SyntaxKind.ConditionalExpression) {
      if (isNullishExpression(checker, current.whenFalse)) {
        current = current.whenTrue;
        depth += 1;
        continue;
      }
      if (isNullishExpression(checker, current.whenTrue)) {
        current = current.whenFalse;
        depth += 1;
        continue;
      }
    }
    break;
  }
  return current;
}

function isValuePreservingParent(checker, child, parent, allowBareStringAssertion = false) {
  if (!parent) return false;
  if (
    (parent.kind === SyntaxKind.ParenthesizedExpression ||
      parent.kind === SyntaxKind.NonNullExpression) &&
    parent.expression === child
  ) {
    return true;
  }
  if (
    parent.expression === child &&
    isTransparentAssertionNode(checker, parent, allowBareStringAssertion)
  ) {
    return true;
  }
  // The left operand of `??` or `||` flows its value into the composite expression.
  if (
    parent.kind === SyntaxKind.BinaryExpression &&
    parent.left === child &&
    (parent.operatorToken?.kind === SyntaxKind.QuestionQuestionToken ||
      parent.operatorToken?.kind === SyntaxKind.BarBarToken)
  ) {
    return true;
  }
  // A conditional whose alternative branch is checker-proven nullish flows the value
  // unchanged whenever the read is present.
  return Boolean(
    parent.kind === SyntaxKind.ConditionalExpression &&
      ((parent.whenTrue === child && isNullishExpression(checker, parent.whenFalse)) ||
        (parent.whenFalse === child && isNullishExpression(checker, parent.whenTrue))),
  );
}

// Climb only value-preserving parents from a storage read or `JSON.parse` value. Never
// climb through arbitrary calls, object/array literals, or non-literal operators, so
// unrelated outer annotations or return types cannot forge a proof.
export function directConsumerEvidenceForValue(checker, valueNode, allowBareStringAssertion = false) {
  const comparisonOperators = [
    SyntaxKind.EqualsEqualsToken,
    SyntaxKind.EqualsEqualsEqualsToken,
    SyntaxKind.ExclamationEqualsToken,
    SyntaxKind.ExclamationEqualsEqualsToken,
  ];
  let current = valueNode;
  let depth = 0;
  while (current && depth < 8) {
    const parent = current.parent;
    if (!parent) return undefined;
    if (
      parent.kind === SyntaxKind.BinaryExpression &&
      comparisonOperators.includes(parent.operatorToken?.kind)
    ) {
      const other = parent.left === current ? parent.right : parent.left;
      const literalType = other && checker.getTypeAtLocation(other);
      if (
        literalType?.flags &
        (TypeFlags.StringLiteral | TypeFlags.NumberLiteral | TypeFlags.BooleanLiteral)
      ) {
        return shapeProofEvidence(
          describeType(checker, literalType, 0, other, new Set()),
          "literalComparison",
          parent,
        );
      }
      return undefined;
    }
    if (isAssertion(parent) && parent.expression === current) {
      const shape =
        shapeFromTypeNode(checker, parent.type) ??
        shapeFromType(checker, checker.getTypeAtLocation(parent), parent);
      const evidence = shapeProofEvidence(shape, "assertion", parent);
      if (evidence) return evidence;
      if (isTransparentAssertionNode(checker, parent, allowBareStringAssertion)) {
        current = parent;
        depth += 1;
        continue;
      }
      return undefined;
    }
    if (parent.kind === SyntaxKind.VariableDeclaration && parent.initializer === current) {
      if (parent.type) {
        return shapeProofEvidence(shapeFromTypeNode(checker, parent.type), "annotatedBinding", parent);
      }
      return undefined;
    }
    if (parent.kind === SyntaxKind.ReturnStatement && parent.expression === current) {
      const fn = enclosingFunctionFor(parent);
      if (fn?.type) return shapeProofEvidence(shapeFromTypeNode(checker, fn.type), "returnType", fn);
      return undefined;
    }
    if (parent.kind === SyntaxKind.ArrowFunction && parent.body === current) {
      if (parent.type) {
        return shapeProofEvidence(shapeFromTypeNode(checker, parent.type), "returnType", parent);
      }
      return undefined;
    }
    if (isValuePreservingParent(checker, current, parent, allowBareStringAssertion)) {
      current = parent;
      depth += 1;
      continue;
    }
    return undefined;
  }
  return undefined;
}

// Collect exact `const` bindings initialized from `sourceNode` through value-preserving
// expressions (or transitively from another collected `const` binding).
export function collectConstAliases(checker, sourceNode, declarations, allowBareStringAssertion = false) {
  const aliases = new Set();
  const matchesSource = (expression) => {
    const unwrapped = unwrapValueSource(checker, expression, allowBareStringAssertion);
    if (unwrapped === sourceNode) return true;
    if (unwrapped?.kind === SyntaxKind.Identifier) {
      const key = symbolKey(symbolAt(checker, unwrapped));
      return key !== undefined && aliases.has(key);
    }
    return false;
  };
  for (let round = 0; round < 5; round += 1) {
    let grew = false;
    for (const declaration of declarations) {
      if (!isConstIdentifierDeclaration(declaration)) continue;
      const key = symbolKey(symbolAt(checker, declaration.name));
      if (key === undefined || aliases.has(key)) continue;
      if (matchesSource(declaration.initializer)) {
        aliases.add(key);
        grew = true;
      }
    }
    if (!grew) break;
  }
  return aliases;
}
