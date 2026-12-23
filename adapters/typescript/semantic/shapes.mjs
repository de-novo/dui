// The value shapes the checker proves for a type.
import { SignatureKind, SymbolFlags, SyntaxKind, TypeFlags } from "./compiler.mjs";

export function describeType(checker, type, depth, at, path) {
  if (!type || depth > 6 || type.isErrorType?.()) return { kind: "unknown" };
  if (type.flags & TypeFlags.Union) {
    return {
      kind: "union",
      members: (type.getTypes?.() ?? []).map((member) =>
        describeType(checker, member, depth + 1, at, new Set(path)),
      ),
    };
  }
  if (type.flags & TypeFlags.Any) return { kind: "unknown", text: "any" };
  if (type.flags & TypeFlags.Unknown) return { kind: "unknown", text: "unknown" };
  if (type.flags & TypeFlags.Undefined) return { kind: "unknown", text: "undefined" };
  if (type.flags & TypeFlags.Null) return { kind: "literal", value: null };
  if (type.flags & (TypeFlags.StringLiteral | TypeFlags.NumberLiteral)) {
    return { kind: "literal", value: type.value };
  }
  if (type.flags & TypeFlags.BooleanLiteral) {
    return { kind: "literal", value: checker.typeToString(type) === "true" };
  }
  if (type.flags & TypeFlags.Boolean) return { kind: "boolean" };
  if (type.flags & TypeFlags.String) return { kind: "string" };
  if (type.flags & TypeFlags.Number) return { kind: "number" };
  if (checker.isArrayType(type)) {
    return {
      kind: "array",
      item: describeType(checker, checker.getTypeArguments(type)[0], depth + 1, at, new Set(path)),
    };
  }
  if (type.flags & TypeFlags.Object) {
    const identity = type.id ?? checker.typeToString(type);
    if (path.has(identity)) return { kind: "unknown", text: "recursive" };
    const properties = checker.getPropertiesOfType(type);
    if (
      (checker.isTupleType?.(type) ?? false) ||
      checker.getIndexInfosOfType(type).length ||
      properties.length > 64 ||
      checker.getSignaturesOfType(type, SignatureKind.Call).length ||
      checker.getSignaturesOfType(type, SignatureKind.Construct).length
    ) {
      return { kind: "unknown", text: checker.typeToString(type) };
    }
    const nextPath = new Set(path);
    nextPath.add(identity);
    const fields = [];
    for (const property of properties) {
      const propertyType =
        typeof checker.getTypeOfSymbol === "function"
          ? checker.getTypeOfSymbol(property)
          : at
            ? checker.getTypeOfSymbolAtLocation(property, at)
            : undefined;
      fields.push({
        name: property.name,
        optional: Boolean(property.flags & SymbolFlags.Optional),
        shape: describeType(checker, propertyType, depth + 1, at, nextPath),
      });
    }
    fields.sort((a, b) => (a.name < b.name ? -1 : Number(a.name > b.name)));
    return { kind: "object", fields };
  }
  return { kind: "unknown", text: checker.typeToString(type) };
}

function meaningfulConsumerShape(checker, type, at) {
  if (!type || type.isErrorType?.()) return { kind: "unknown" };
  const text = checker.typeToString(type);
  if (["any", "unknown", "undefined", "void"].includes(text)) return { kind: "unknown", text };
  return describeType(checker, type, 0, at, new Set());
}

function typeFromNode(checker, node) {
  if (!node || typeof checker.getTypeFromTypeNode !== "function") return undefined;
  try {
    return checker.getTypeFromTypeNode(node);
  } catch {
    return undefined;
  }
}

function promiseTypeArgumentNode(node) {
  if (
    node?.kind === SyntaxKind.TypeReference &&
    node.typeName?.text === "Promise" &&
    Array.isArray(node.typeArguments) &&
    node.typeArguments.length === 1
  ) {
    return node.typeArguments[0];
  }
  return undefined;
}

function bodyTypeFromTypeNode(checker, node) {
  let current = node;
  let depth = 0;
  while (depth < 4) {
    const inner = promiseTypeArgumentNode(current);
    if (!inner) break;
    current = inner;
    depth += 1;
  }
  return typeFromNode(checker, current);
}

export function shapeFromTypeNode(checker, node) {
  const type = bodyTypeFromTypeNode(checker, node);
  return type ? meaningfulConsumerShape(checker, type, node) : undefined;
}

export function shapeFromType(checker, type, at) {
  return type ? meaningfulConsumerShape(checker, type, at) : undefined;
}

function isNullishShape(shape) {
  return Boolean(
    (shape?.kind === "literal" && shape.value === null) ||
      (shape?.kind === "unknown" && shape.text === "undefined"),
  );
}

export function isBareStorageStringShape(shape) {
  if (!shape) return false;
  if (shape.kind === "string") return true;
  if (shape.kind !== "union" || !Array.isArray(shape.members) || !shape.members.length) {
    return false;
  }
  let hasString = false;
  for (const member of shape.members) {
    if (member?.kind === "string") hasString = true;
    else if (!isNullishShape(member)) return false;
  }
  return hasString;
}

function isOnlyNullishShape(shape) {
  if (!shape) return true;
  if (isNullishShape(shape)) return true;
  return Boolean(
    shape.kind === "union" &&
      Array.isArray(shape.members) &&
      shape.members.length > 0 &&
      shape.members.every((member) => isOnlyNullishShape(member)),
  );
}

export function isStructuredShape(shape) {
  if (!shape) return false;
  if (shape.kind === "object" || shape.kind === "array") return true;
  if (shape.kind === "union" && Array.isArray(shape.members)) {
    return shape.members.some((member) => isStructuredShape(member));
  }
  return false;
}

export function shapeProofEvidence(shape, kind, node, allowBareString = false) {
  if (!shape || shape.kind === "unknown" || isOnlyNullishShape(shape)) return undefined;
  if (!allowBareString && isBareStorageStringShape(shape)) return undefined;
  return { shape, proof: { kind, node } };
}

export function isNullishExpression(checker, node) {
  if (!node) return false;
  const type = checker.getTypeAtLocation(node);
  if (!type) return false;
  if (type.flags & (TypeFlags.Null | TypeFlags.Undefined)) return true;
  if (type.flags & TypeFlags.Union) {
    const members = type.getTypes?.() ?? [];
    return (
      members.length > 0 &&
      members.every((member) => Boolean(member.flags & (TypeFlags.Null | TypeFlags.Undefined)))
    );
  }
  return false;
}
