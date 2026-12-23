// What the code after a `fetch` call proves about its request and response.
import { SyntaxKind, TypeFlags } from "./compiler.mjs";
import { shapeFromTypeNode } from "./shapes.mjs";
import { enclosingFunctionFor, isAssertion, propertyAccessNamed } from "./syntax.mjs";

/** The type argument of `response.json<T>()`. */
function genericShape(checker, call) {
  return Array.isArray(call.typeArguments) && call.typeArguments.length === 1
    ? shapeFromTypeNode(checker, call.typeArguments[0])
    : undefined;
}

function jsonCallEvidence(checker, root) {
  let consumesJson = false;
  let shape;
  const visit = (node) => {
    if (!node || shape?.kind === "object") return;
    if (node.kind === SyntaxKind.CallExpression && propertyAccessNamed(node.expression, "json")) {
      consumesJson = true;
      const generic = genericShape(checker, node);
      if (generic && generic.kind !== "unknown") shape = generic;
      const parent = node.parent;
      if (isAssertion(parent)) {
        const asserted = shapeFromTypeNode(checker, parent.type);
        if (asserted && asserted.kind !== "unknown") shape = asserted;
      }
    }
    if (typeof node.forEachChild === "function") node.forEachChild(visit);
  };
  visit(root);
  return { consumesJson, shape };
}

export function responseShapeForFetch(checker, fetchCall) {
  let consumesJson = false;
  let chainedShape;
  let node = fetchCall.parent;
  let depth = 0;
  while (node && depth < 12) {
    if (node.kind === SyntaxKind.CallExpression && propertyAccessNamed(node.expression, "json")) {
      consumesJson = true;
      const generic = genericShape(checker, node);
      if (generic && generic.kind !== "unknown") chainedShape = generic;
    }
    if (node.kind === SyntaxKind.CallExpression && propertyAccessNamed(node.expression, "then")) {
      for (const argument of node.arguments ?? []) {
        const evidence = jsonCallEvidence(checker, argument);
        consumesJson ||= evidence.consumesJson;
        if (evidence.shape && evidence.shape.kind !== "unknown") chainedShape = evidence.shape;
      }
    }
    if (!consumesJson) {
      node = node.parent;
      depth += 1;
      continue;
    }
    if (isAssertion(node)) {
      return shapeFromTypeNode(checker, node.type) ?? chainedShape;
    }
    if (node.kind === SyntaxKind.VariableDeclaration && node.type) {
      return shapeFromTypeNode(checker, node.type) ?? chainedShape;
    }
    if (node.kind === SyntaxKind.ReturnStatement) {
      const fn = enclosingFunctionFor(node);
      if (fn?.type) return shapeFromTypeNode(checker, fn.type) ?? chainedShape;
    }
    node = node.parent;
    depth += 1;
  }
  return chainedShape;
}

export function literalMethodForFetch(checker, node) {
  const init = node.arguments?.[1];
  if (init?.kind !== SyntaxKind.ObjectLiteralExpression) return undefined;
  for (const property of init.properties ?? []) {
    if (property?.kind !== SyntaxKind.PropertyAssignment || property.name?.text !== "method") continue;
    const type = checker.getTypeAtLocation(property.initializer);
    if (type?.flags & TypeFlags.StringLiteral) return String(type.value);
  }
  return undefined;
}
