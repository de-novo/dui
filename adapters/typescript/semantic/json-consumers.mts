// What `JSON.parse` and `JSON.stringify` calls prove about a stored value.
import { SyntaxKind } from "./compiler.mjs";
import {
  declarationIsDefaultLibrary,
  isDefaultLibraryMember,
  symbolAt,
  symbolKey,
} from "./default-library.mjs";
import { isNodeModulesPath } from "./modules.mjs";
import { describeType, isNullishExpression } from "./shapes.mjs";
import { declarationNode } from "./syntax.mjs";
import {
  collectConstAliases,
  directConsumerEvidenceForValue,
  unwrapValueSource,
} from "./value-flow.mjs";

// Platform JSON serializer entry points; membership is proven against the default library
// exactly like storage reads, so a userland `JSON` shadow never produces a proof.
const JSON_PARSE = { owner: "JSON", members: ["parse"] };
const JSON_STRINGIFY = { owner: "JSON", members: ["stringify"] };

// ECMAScript applies a `JSON.parse` reviver only when it is callable and a
// `JSON.stringify` replacer only when it is callable or an array. A checker-proven
// `null`/`undefined` second argument is inert, so the first argument's type is the
// exact parsed or serialized shape; anything else is not a shape proof.
export function isInertJsonSecondArgument(checker: any, argument: any) {
  if (!argument) return true;
  return isNullishExpression(checker, argument);
}

function isDefaultJsonCall(
  program: any,
  checker: any,
  node: any,
  member: { owner?: string; members: string[] },
) {
  return Boolean(
    node?.kind === SyntaxKind.CallExpression &&
    isDefaultLibraryMember(program, symbolAt(checker, node.expression), member),
  );
}

// Find every platform `JSON.parse` call consuming `readCall` directly or through exact
// `const` copies. Active revivers are tracked separately so they never fall back to raw
// storage consumer rules.
function jsonParseConsumersForRead(
  program: any,
  checker: any,
  readCall: any,
  calls: any[],
  declarations: any[],
) {
  const readAliases = collectConstAliases(checker, readCall, declarations, true);
  const inert = [];
  let sawActiveReviver = false;
  for (const call of calls) {
    if (call === readCall || !call.arguments?.length) continue;
    const first = unwrapValueSource(checker, call.arguments[0], true);
    const fromRead =
      first === readCall ||
      (first?.kind === SyntaxKind.Identifier &&
        readAliases.has(symbolKey(symbolAt(checker, first))));
    if (!fromRead) continue;
    if (!isDefaultJsonCall(program, checker, call, JSON_PARSE)) continue;
    if (!isInertJsonSecondArgument(checker, call.arguments[1])) {
      sawActiveReviver = true;
      continue;
    }
    inert.push(call);
  }
  return { inert, sawActiveReviver };
}

// A user-defined type-guard signature: the checker resolves a type predicate whose
// declaration is project code, never the default library or an installed package.
function typePredicateForGuardCall(program: any, checker: any, call: any) {
  if (
    typeof checker.getResolvedSignature !== "function" ||
    typeof checker.getTypePredicateOfSignature !== "function"
  ) {
    return undefined;
  }
  let signature;
  try {
    signature = checker.getResolvedSignature(call);
  } catch {
    return undefined;
  }
  if (!signature) return undefined;
  let predicate;
  try {
    predicate = checker.getTypePredicateOfSignature(signature);
  } catch {
    return undefined;
  }
  if (!predicate || typeof predicate.parameterIndex !== "number" || !predicate.type) {
    return undefined;
  }
  // Signature declarations are lightweight references in the official checker API:
  // resolving them yields the syntax node but drops the path, so provenance checks
  // must read the raw reference.
  const rawDeclaration = signature.declaration;
  const resolved = declarationNode(rawDeclaration);
  const path =
    rawDeclaration?.path ?? rawDeclaration?.fileName ?? resolved?.path ?? resolved?.fileName;
  if (typeof path !== "string" || isNodeModulesPath(path)) return undefined;
  if (declarationIsDefaultLibrary(program, rawDeclaration)) return undefined;
  return predicate;
}

// Prove that the parsed value flows into a user-defined type guard, either directly
// (`isUser(JSON.parse(...))`) or through exact `const` copies. Conflicting or absent
// proofs produce no evidence; the consumer then stays opaque.
function typeGuardEvidenceForParse(
  program: any,
  checker: any,
  parseCall: any,
  parseAliases: Set<unknown>,
  calls: any[],
) {
  const matches = [];
  for (const call of calls) {
    if (call === parseCall) continue;
    const indexes: number[] = [];
    (call.arguments ?? []).forEach((argument: any, index: number) => {
      const unwrapped = unwrapValueSource(checker, argument, false);
      if (unwrapped === parseCall) {
        indexes.push(index);
        return;
      }
      if (
        unwrapped?.kind === SyntaxKind.Identifier &&
        parseAliases.has(symbolKey(symbolAt(checker, unwrapped)))
      ) {
        indexes.push(index);
      }
    });
    if (!indexes.length) continue;
    const predicate = typePredicateForGuardCall(program, checker, call);
    if (!predicate || !indexes.includes(predicate.parameterIndex)) continue;
    matches.push({ call, predicate });
  }
  if (!matches.length) return { status: "none" };
  const proven = new Map();
  for (const match of matches) {
    const shape = describeType(checker, match.predicate.type, 0, match.call, new Set());
    if (!shape || shape.kind === "unknown") continue;
    const key = JSON.stringify(shape);
    if (!proven.has(key)) proven.set(key, { shape, match });
  }
  if (proven.size === 0) return { status: "none" };
  if (proven.size > 1) return { status: "conflict" };
  const first = proven.values().next().value;
  return {
    status: "proven",
    evidence: { shape: first.shape, proof: { kind: "typeGuard", node: first.match.call } },
  };
}

function aliasConsumerEvidenceForParse(sf: any, checker: any, parseAliases: Set<unknown>) {
  if (!parseAliases.size) return undefined;
  const proven = new Map();
  const visit = (node: any) => {
    if (!node) return;
    if (
      node.kind === SyntaxKind.Identifier &&
      !(node.parent?.kind === SyntaxKind.VariableDeclaration && node.parent.name === node) &&
      !(node.parent?.kind === SyntaxKind.PropertyAccessExpression && node.parent.name === node) &&
      !(node.parent?.kind === SyntaxKind.PropertyAssignment && node.parent.name === node) &&
      parseAliases.has(symbolKey(symbolAt(checker, node)))
    ) {
      const evidence = directConsumerEvidenceForValue(checker, node, false);
      if (evidence) {
        const key = JSON.stringify(evidence.shape);
        if (!proven.has(key)) proven.set(key, evidence);
      }
    }
    if (typeof node.forEachChild === "function") node.forEachChild(visit);
  };
  visit(sf);
  if (proven.size !== 1) return undefined;
  return proven.values().next().value;
}

function consumerEvidenceForParse(
  sf: any,
  program: any,
  checker: any,
  parseCall: any,
  calls: any[],
  declarations: any[],
) {
  const parseAliases = collectConstAliases(checker, parseCall, declarations, false);
  const guard = typeGuardEvidenceForParse(program, checker, parseCall, parseAliases, calls);
  if (guard.status === "proven") return guard.evidence;
  if (guard.status === "conflict") return undefined;
  const direct = directConsumerEvidenceForValue(checker, parseCall, false);
  if (direct) return direct;
  return aliasConsumerEvidenceForParse(sf, checker, parseAliases);
}

export function consumerEvidenceForRead(
  sf: any,
  program: any,
  checker: any,
  readCall: any,
  calls: any[],
  declarations: any[],
) {
  const parsed = jsonParseConsumersForRead(program, checker, readCall, calls, declarations);
  if (parsed.sawActiveReviver) return { parsed: true, consumers: [] };
  if (parsed.inert.length) {
    const consumers = parsed.inert
      .map((call) => consumerEvidenceForParse(sf, program, checker, call, calls, declarations))
      .filter(Boolean);
    return { parsed: true, consumers };
  }
  const direct = directConsumerEvidenceForValue(checker, readCall, true);
  return { parsed: false, consumers: direct ? [direct] : [] };
}

export function resolveConstJsonStringify(
  program: any,
  checker: any,
  expression: any,
  constInitBySymbol: Map<unknown, any>,
  depth = 0,
) {
  if (!expression || depth > 4) return undefined;
  const unwrapped = unwrapValueSource(checker, expression, true);
  if (isDefaultJsonCall(program, checker, unwrapped, JSON_STRINGIFY)) {
    return unwrapped;
  }
  if (unwrapped?.kind === SyntaxKind.Identifier) {
    const key = symbolKey(symbolAt(checker, unwrapped));
    const initializer = key !== undefined ? constInitBySymbol.get(key) : undefined;
    if (initializer) {
      return resolveConstJsonStringify(program, checker, initializer, constInitBySymbol, depth + 1);
    }
  }
  return undefined;
}
