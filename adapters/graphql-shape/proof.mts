import { openSync, readSync, closeSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { TextDecoder } from "node:util";
import {
  buildASTSchema,
  buildClientSchema,
  introspectionFromSchema,
  isEnumType,
  isInterfaceType,
  isListType,
  isNonNullType,
  isObjectType,
  isScalarType,
  isTypeSubTypeOf,
  isUnionType,
  lexicographicSortSchema,
  parse,
  validate,
  validateSchema,
  visit,
  type DocumentNode,
  type FieldNode,
  type FragmentDefinitionNode,
  type GraphQLSchema,
  type GraphQLType,
  type OperationDefinitionNode,
  type SelectionSetNode,
} from "graphql";

const MAX_SCAN_FILES = 8192;
const MAX_SCHEMA_BYTES = 128 * 1024 * 1024;
const MAX_DEPTH = 32;
const SKIPPED_DIRECTORIES = new Set([".git", ".hg", ".svn", "node_modules", "target"]);

type OperationRequest = {
  query: string;
  operationName: string | null;
  method?: string;
};

type ProofInput = {
  projectRoot: string;
  requests: OperationRequest[];
};

type Shape = Record<string, unknown>;

type ProofResult =
  | {
      status: "proven";
      shape: Shape;
      schemaPath: string;
      schemaKind: "introspection" | "sdl";
    }
  | {
      status: "unproven";
      reason: string;
    };

type Candidate = {
  path: string;
  kind: "introspection" | "sdl";
  schema: GraphQLSchema;
  identity: string;
};

class ShapeProofError extends Error {}

function compareText(left: string, right: string): number {
  return left < right ? -1 : left > right ? 1 : 0;
}

const PROBE_BYTES = 8192;

/** The first bytes of a file, or nothing when it cannot be read. */
function beginning(file: string): Buffer {
  let fd: number | undefined;
  try {
    fd = openSync(file, "r");
    const probe = Buffer.alloc(PROBE_BYTES);
    return probe.subarray(0, readSync(fd, probe, 0, probe.length, 0));
  } catch {
    return Buffer.alloc(0);
  } finally {
    if (fd !== undefined) closeSync(fd);
  }
}

/**
 * Whether a file that begins so can hold a schema. An introspection result is a JSON object, and a
 * GraphQL document begins with a definition or its description (GraphQL §2.2, §3), after what the
 * grammar ignores. Scripts, sheets and markup are told apart here, without reading them whole.
 */
function mayHoldSchema(probe: Buffer): boolean {
  if (probe.length === 0 || probe.includes(0)) return false;
  const text = probe.toString("utf8").replace(/^(?:[\uFEFF\s,]|#[^\r\n]*(?:[\r\n]|$))+/, "");
  if (text === "") return probe.length === PROBE_BYTES;
  return /^(?:[{"]|(?:schema|type|interface|union|enum|input|scalar|directive|extend|query|mutation|subscription|fragment)(?![\w$]))/.test(
    text,
  );
}

/** Whether a JSON file, such as a source map, says nothing about a schema. */
function isOtherJson(bytes: Buffer): boolean {
  return (
    /^\uFEFF?\s*\{\s*["}]/.test(bytes.toString("utf8", 0, PROBE_BYTES)) &&
    !bytes.includes('"__schema"')
  );
}

function decodeUtf8(bytes: Buffer): string | null {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return null;
  }
}

function canonicalize(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(canonicalize);
  if (!value || typeof value !== "object") return value;
  const input = value as Record<string, unknown>;
  const out: Record<string, unknown> = {};
  for (const key of Object.keys(input).sort(compareText)) {
    if (
      key === "description" ||
      key === "deprecationReason" ||
      key === "isDeprecated" ||
      key === "specifiedByURL" ||
      key === "isOneOf"
    ) {
      continue;
    }
    out[key] = canonicalize(input[key]);
  }
  return out;
}

function schemaIdentity(schema: GraphQLSchema): string {
  const introspection = introspectionFromSchema(lexicographicSortSchema(schema), {
    descriptions: false,
    directiveIsRepeatable: true,
    inputValueDeprecation: true,
    schemaDescription: false,
    specifiedByUrl: true,
  }) as unknown as { __schema: unknown };
  return JSON.stringify(canonicalize(introspection.__schema));
}

function introspectionValue(value: unknown): unknown {
  if (!value || typeof value !== "object" || Array.isArray(value)) return undefined;
  const object = value as Record<string, unknown>;
  if (object.__schema && typeof object.__schema === "object") return object;
  const data = object.data;
  if (data && typeof data === "object" && !Array.isArray(data)) {
    const nested = (data as Record<string, unknown>).__schema;
    if (nested && typeof nested === "object") return { __schema: nested };
  }
  return undefined;
}

function validSchema(schema: GraphQLSchema): boolean {
  return validateSchema(schema).length === 0;
}

function sdlCandidate(text: string): GraphQLSchema | null {
  if (
    !/(^|[^\p{L}_$])(schema|type|interface|union|enum|input|scalar|directive)(\s|[@={]|$)/u.test(
      text,
    )
  ) {
    return null;
  }
  let document: DocumentNode;
  try {
    document = parse(text);
  } catch {
    return null;
  }
  const hasTypeSystemDefinition = document.definitions.some(
    (definition) =>
      definition.kind === "SchemaDefinition" ||
      definition.kind === "SchemaExtension" ||
      definition.kind === "DirectiveDefinition" ||
      definition.kind.endsWith("TypeDefinition") ||
      definition.kind.endsWith("TypeExtension"),
  );
  if (!hasTypeSystemDefinition) return null;
  try {
    const schema = buildASTSchema(document);
    return validSchema(schema) ? schema : null;
  } catch {
    return null;
  }
}

function schemasInText(text: string): {
  introspection: GraphQLSchema | null;
  sdl: GraphQLSchema | null;
} {
  let introspection: GraphQLSchema | null = null;
  const trimmed = text.replace(/^\uFEFF/, "").trimStart();
  if (trimmed.startsWith("{")) {
    try {
      const json: unknown = JSON.parse(trimmed);
      const input = introspectionValue(json);
      if (input) {
        const schema = buildClientSchema(input as Parameters<typeof buildClientSchema>[0]);
        if (validSchema(schema)) introspection = schema;
      }
    } catch {
      // Content, not the file name, decides candidacy: non-schema JSON is not a candidate.
    }
  }
  return { introspection, sdl: sdlCandidate(text) };
}

function scanSchemas(projectRoot: string): {
  candidates: Candidate[];
  files: number;
  textFiles: number;
  truncated: string | null;
} {
  const candidates: Candidate[] = [];
  const identities = new Set<string>();
  let files = 0;
  let textFiles = 0;
  let schemaBytes = 0;
  let truncated: string | null = null;

  const walk = (directory: string): void => {
    if (truncated) return;
    let entries;
    try {
      entries = readdirSync(directory, { withFileTypes: true }).sort((left, right) =>
        compareText(left.name, right.name),
      );
    } catch {
      return;
    }
    for (const entry of entries) {
      if (truncated) return;
      const file = path.join(directory, entry.name);
      if (entry.isSymbolicLink()) continue;
      if (entry.isDirectory()) {
        if (!SKIPPED_DIRECTORIES.has(entry.name)) walk(file);
        continue;
      }
      if (!entry.isFile()) continue;
      files += 1;
      if (files > MAX_SCAN_FILES) {
        truncated = `GraphQL schema scan stopped at ${MAX_SCAN_FILES} regular files`;
        return;
      }
      if (!mayHoldSchema(beginning(file))) continue;
      let bytes: Buffer;
      try {
        bytes = readFileSync(file);
      } catch {
        continue;
      }
      if (isOtherJson(bytes)) continue;
      const text = decodeUtf8(bytes);
      if (text === null) continue;
      schemaBytes += bytes.length;
      if (schemaBytes > MAX_SCHEMA_BYTES) {
        truncated = `GraphQL schema scan stopped at ${MAX_SCHEMA_BYTES} bytes of possible schemas`;
        return;
      }
      textFiles += 1;
      const found = schemasInText(text);
      const relative = path.relative(projectRoot, file).split(path.sep).join("/");
      for (const [kind, schema] of [
        ["introspection", found.introspection],
        ["sdl", found.sdl],
      ] as const) {
        if (!schema) continue;
        const identity = schemaIdentity(schema);
        if (identities.has(identity)) continue;
        identities.add(identity);
        candidates.push({ path: relative, kind, schema, identity });
      }
    }
  };
  walk(projectRoot);
  candidates.sort(
    (left, right) => compareText(left.path, right.path) || compareText(left.kind, right.kind),
  );
  return { candidates, files, textFiles, truncated };
}

function literalBooleanArgument(node: { arguments?: readonly unknown[] }): boolean | null {
  const argument = node.arguments?.find((entry) => {
    const candidate = entry as { name?: { value?: unknown }; value?: { kind?: unknown } };
    return candidate.name?.value === "if";
  }) as { value?: { kind?: unknown; value?: unknown } } | undefined;
  if (argument?.value?.kind !== "BooleanValue" || typeof argument.value.value !== "boolean")
    return null;
  return argument.value.value;
}

function directiveProofError(document: DocumentNode): string | null {
  let error: string | null = null;
  visit(document, {
    Directive(directive) {
      if (error) return;
      const name = directive.name.value;
      if (name !== "skip" && name !== "include") {
        error = `directive @${name} is outside the closed literal proof set`;
        return;
      }
      if (literalBooleanArgument(directive) === null) {
        error = `directive @${name} does not use a literal Boolean if argument`;
      }
    },
  });
  return error;
}

function selected(selection: {
  directives?: readonly { name: { value: string }; arguments?: readonly unknown[] }[];
}): boolean {
  let include = true;
  for (const directive of selection.directives ?? []) {
    const value = literalBooleanArgument(directive);
    if (directive.name.value === "skip" && value === true) include = false;
    if (directive.name.value === "include" && value === false) include = false;
  }
  return include;
}

function compositeConcreteType(schema: GraphQLSchema, type: GraphQLType) {
  if (isObjectType(type)) return type;
  if (isInterfaceType(type) || isUnionType(type)) {
    const possible = schema.getPossibleTypes(type);
    if (possible.length === 1) return possible[0];
    throw new ShapeProofError(`abstract type ${type.name} has no single proven concrete type`);
  }
  throw new ShapeProofError(`type ${type.toString()} is not a composite result type`);
}

function fragmentApplies(
  schema: GraphQLSchema,
  concrete: ReturnType<typeof compositeConcreteType>,
  type: GraphQLType,
): boolean {
  if (isObjectType(type)) return type.name === concrete.name;
  if ((isInterfaceType(type) || isUnionType(type)) && isTypeSubTypeOf(schema, concrete, type))
    return true;
  return false;
}

type CollectedField = {
  node: FieldNode;
  selectionSets: SelectionSetNode[];
};

function collectFields(
  schema: GraphQLSchema,
  concrete: ReturnType<typeof compositeConcreteType>,
  selectionSets: readonly SelectionSetNode[],
  fragments: ReadonlyMap<string, FragmentDefinitionNode>,
  depth: number,
): CollectedField[] {
  if (depth > MAX_DEPTH)
    throw new ShapeProofError(`selection proof exceeds ${MAX_DEPTH} nested levels`);
  const fields = new Map<string, CollectedField>();
  const add = (selectionSet: SelectionSetNode): void => {
    for (const selection of selectionSet.selections) {
      if (!selected(selection)) continue;
      if (selection.kind === "Field") {
        const responseKey = selection.alias?.value ?? selection.name.value;
        const existing = fields.get(responseKey);
        if (existing) {
          if (selection.selectionSet) existing.selectionSets.push(selection.selectionSet);
        } else {
          fields.set(responseKey, {
            node: selection,
            selectionSets: selection.selectionSet ? [selection.selectionSet] : [],
          });
        }
        continue;
      }
      if (selection.kind === "InlineFragment") {
        if (!selection.typeCondition) {
          collectInto(selection.selectionSet);
          continue;
        }
        const type = schema.getType(selection.typeCondition.name.value);
        if (type && fragmentApplies(schema, concrete, type)) collectInto(selection.selectionSet);
        continue;
      }
      if (selection.kind === "FragmentSpread") {
        const fragment = fragments.get(selection.name.value);
        if (!fragment) continue;
        const type = schema.getType(fragment.typeCondition.name.value);
        if (type && fragmentApplies(schema, concrete, type)) collectInto(fragment.selectionSet);
      }
    }
  };
  const collectInto = (selectionSet: SelectionSetNode): void => {
    for (const nested of collectFields(schema, concrete, [selectionSet], fragments, depth + 1)) {
      const responseKey = nested.node.alias?.value ?? nested.node.name.value;
      const existing = fields.get(responseKey);
      if (existing) {
        existing.selectionSets.push(...nested.selectionSets);
      } else {
        fields.set(responseKey, nested);
      }
    }
  };
  for (const selectionSet of selectionSets) add(selectionSet);
  return [...fields.values()];
}

function nullable(shape: Shape): Shape {
  return { kind: "union", members: [shape, { kind: "literal", value: null }] };
}

function shapeForComposite(
  schema: GraphQLSchema,
  type: GraphQLType,
  selectionSets: readonly SelectionSetNode[],
  fragments: ReadonlyMap<string, FragmentDefinitionNode>,
  depth: number,
): Shape {
  const concrete = compositeConcreteType(schema, type);
  const fields = collectFields(schema, concrete, selectionSets, fragments, depth + 1).map(
    (field) => {
      if (field.node.name.value === "__typename") {
        return {
          name: field.node.alias?.value ?? field.node.name.value,
          shape: { kind: "literal", value: concrete.name },
        };
      }
      const definition = concrete.getFields()[field.node.name.value];
      if (!definition)
        throw new ShapeProofError(`field ${concrete.name}.${field.node.name.value} is not defined`);
      return {
        name: field.node.alias?.value ?? field.node.name.value,
        shape: shapeForType(schema, definition.type, field.selectionSets, fragments, depth + 1),
      };
    },
  );
  return { kind: "object", fields };
}

function shapeForType(
  schema: GraphQLSchema,
  type: GraphQLType,
  selectionSets: readonly SelectionSetNode[],
  fragments: ReadonlyMap<string, FragmentDefinitionNode>,
  depth: number,
): Shape {
  if (depth > MAX_DEPTH)
    throw new ShapeProofError(`selection proof exceeds ${MAX_DEPTH} nested levels`);
  let isNullable = true;
  let inner = type;
  if (isNonNullType(inner)) {
    isNullable = false;
    inner = inner.ofType;
  }
  let shape: Shape;
  if (isScalarType(inner)) {
    if (inner.name === "String" || inner.name === "ID") shape = { kind: "string" };
    else if (inner.name === "Boolean") shape = { kind: "boolean" };
    else if (inner.name === "Int" || inner.name === "Float") shape = { kind: "number" };
    else throw new ShapeProofError(`custom scalar ${inner.name} has unknown serialization`);
  } else if (isEnumType(inner)) {
    shape = {
      kind: "union",
      members: inner.getValues().map((value) => ({ kind: "literal", value: value.name })),
    };
  } else if (isListType(inner)) {
    shape = {
      kind: "array",
      item: shapeForType(schema, inner.ofType, selectionSets, fragments, depth + 1),
    };
  } else {
    shape = shapeForComposite(schema, inner, selectionSets, fragments, depth + 1);
  }
  return isNullable ? nullable(shape) : shape;
}

function operationFor(
  document: DocumentNode,
  operationName: string | null,
): OperationDefinitionNode {
  const operations = document.definitions.filter(
    (definition): definition is OperationDefinitionNode =>
      definition.kind === "OperationDefinition",
  );
  if (operationName) {
    const operation = operations.find((entry) => entry.name?.value === operationName);
    if (!operation)
      throw new ShapeProofError(`operation ${operationName} is not present in the document`);
    return operation;
  }
  if (operations.length !== 1) {
    throw new ShapeProofError("the document does not select exactly one operation");
  }
  return operations[0];
}

function proveOperation(
  schema: GraphQLSchema,
  document: DocumentNode,
  operationName: string | null,
  method: string | undefined,
): Shape {
  const directiveError = directiveProofError(document);
  if (directiveError) throw new ShapeProofError(directiveError);
  const operation = operationFor(document, operationName);
  if (operation.operation === "subscription") {
    throw new ShapeProofError(
      "subscription operations do not have a single GraphQL-over-HTTP response shape",
    );
  }
  if (method?.toUpperCase() === "GET" && operation.operation === "mutation") {
    throw new ShapeProofError("mutation operations cannot execute over GET");
  }
  const root =
    operation.operation === "query"
      ? schema.getQueryType()
      : operation.operation === "mutation"
        ? schema.getMutationType()
        : undefined;
  if (!root) throw new ShapeProofError(`the schema has no ${operation.operation} root type`);
  const fragments = new Map<string, FragmentDefinitionNode>();
  for (const definition of document.definitions) {
    if (definition.kind === "FragmentDefinition") fragments.set(definition.name.value, definition);
  }
  const data = shapeForComposite(schema, root, [operation.selectionSet], fragments, 0);
  return { kind: "object", fields: [{ name: "data", shape: data }] };
}

/**
 * The answer that every schema which allows the operation gives it. A project can keep the schema of
 * one backend twice, for example as SDL and as an introspection result that differs elsewhere.
 */
function agreedProof(
  candidates: Candidate[],
  document: DocumentNode,
  request: OperationRequest,
): ProofResult {
  let shapes: Shape[];
  try {
    shapes = candidates.map(({ schema }) =>
      proveOperation(schema, document, request.operationName, request.method),
    );
  } catch (error) {
    return { status: "unproven", reason: (error as Error).message };
  }
  if (new Set(shapes.map((shape) => JSON.stringify(shape))).size > 1) {
    return {
      status: "unproven",
      reason: `${candidates.length} GraphQL schema candidates validate the operation document and differ in its answer`,
    };
  }
  const [candidate] = candidates;
  return {
    status: "proven",
    shape: shapes[0],
    schemaPath: candidate.path,
    schemaKind: candidate.kind,
  };
}

function prove(input: ProofInput) {
  const scan = scanSchemas(input.projectRoot);
  const results: ProofResult[] = [];
  for (const request of input.requests) {
    if (scan.truncated) {
      results.push({ status: "unproven", reason: scan.truncated });
      continue;
    }
    let document: DocumentNode;
    try {
      document = parse(request.query);
    } catch (error) {
      results.push({
        status: "unproven",
        reason: `operation document does not parse: ${(error as Error).message}`,
      });
      continue;
    }
    const outcomes = scan.candidates.map((candidate) => ({
      candidate,
      errors: validate(candidate.schema, document),
    }));
    const validating = outcomes.filter((outcome) => outcome.errors.length === 0);
    if (validating.length === 0) {
      let reason: string;
      if (outcomes.length === 0) {
        reason = "no GraphQL schema candidate was found in the project";
      } else if (outcomes.length === 1) {
        reason = `operation document fails GraphQL validation: ${outcomes[0].errors[0]?.message ?? "unknown validation error"}`;
      } else {
        reason = "no GraphQL schema candidate validates the operation document";
      }
      results.push({ status: "unproven", reason });
      continue;
    }
    results.push(
      agreedProof(
        validating.map(({ candidate }) => candidate),
        document,
        request,
      ),
    );
  }
  return {
    scan: {
      files: scan.files,
      textFiles: scan.textFiles,
      candidates: scan.candidates.map((candidate) => ({
        path: candidate.path,
        kind: candidate.kind,
      })),
      ...(scan.truncated ? { truncated: scan.truncated } : {}),
    },
    results,
  };
}

const inputPath = process.argv[2];
if (!inputPath) {
  process.stderr.write("usage: proof.mjs INPUT.json\n");
  process.exit(2);
}
try {
  const input = JSON.parse(readFileSync(inputPath, "utf8")) as ProofInput;
  process.stdout.write(JSON.stringify(prove(input)));
} catch (error) {
  process.stderr.write((error as Error).message);
  process.exit(3);
}
