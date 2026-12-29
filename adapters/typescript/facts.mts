import type { Syntax, Type, Shape, Scope, Rule, Fact } from "./contracts.mjs";
import type { NodeHandle, UnionType, LiteralType } from "typescript/sync";
import type { SourceFile } from "typescript/ast";
type Declaration = Syntax | NodeHandle;
type Diagnostic = { code: number };
type SnapshotParams = { openProjects: string[] };
type CompilerApiBoundary = {
  createSnapshot?: (params: SnapshotParams) => any;
  updateSnapshot?: (params: SnapshotParams) => any;
  close: () => void;
};

function createCompilerSnapshot(api: CompilerApiBoundary, params: SnapshotParams): any {
  const create = api.createSnapshot;
  if (typeof create === "function") return create.call(api, params);
  const update = api.updateSnapshot;
  if (typeof update === "function") return update.call(api, params);
  throw Error("installed TypeScript does not expose API.createSnapshot or API.updateSnapshot");
}

function configuredProject(snapshot: any, config: string): any {
  const configured = snapshot?.getConfiguredProject;
  if (typeof configured === "function") return configured.call(snapshot, config);
  const byId = snapshot?.getProject;
  if (typeof byId === "function") return byId.call(snapshot, config);
  throw Error(
    "installed TypeScript does not expose Snapshot.getConfiguredProject or Snapshot.getProject",
  );
}

// The installed project compiler owns resolution, alias chasing and all type queries.
import { readFileSync, writeSync } from "node:fs";
import { resolve, relative, sep } from "node:path";
import {
  createTypeScriptCompilerRequire,
  importTypeScriptApi,
  typeScriptApiDisplayName,
  type TypeScriptCompilerCandidate,
} from "../typescript-compiler-discovery.mjs";

type Query = { id: string; file: string; start: number; end: number };
const [root, planPath] = process.argv.slice(2);
const { compiler: compilerSelection, rules, scopes, queries, attributes, literalKinds, controlSymbols }: {
  compiler: TypeScriptCompilerCandidate;
  rules: Rule[];
  scopes: Scope[];
  attributes: string[];
  controlSymbols: string[];
  literalKinds: (keyof typeof K)[];
  queries: [string, Query[]][] | null;
} = JSON.parse(readFileSync(planPath, "utf8"));
const compilerRequire = createTypeScriptCompilerRequire(compilerSelection);

async function loadOfficial(part: string) {
  const loaded = await importTypeScriptApi(compilerSelection, part);
  if (!loaded.module) {
    throw Error(
      `installed TypeScript does not expose ${typeScriptApiDisplayName(part, loaded.specifier)}`,
    );
  }
  return loaded.module as any;
}
// Only the compiler API boundary differs. Both versions use the same fact extractor.
async function openCompiler() {
  if (compilerSelection.version?.startsWith("6.")) {
    const ts = compilerRequire("typescript");
    return {
      version: ts.version,
      enums: ts,
      ast: ts,
      project(config: string) {
        const parsed = ts.getParsedCommandLineOfConfigFile(
          config,
          {},
          {
            ...ts.sys,
            onUnRecoverableConfigFileDiagnostic(diagnostic: { messageText: unknown }) {
              throw Error(ts.flattenDiagnosticMessageText(diagnostic.messageText, "\n"));
            },
          },
        );
        if (!parsed) throw Error("compiler did not open " + config);
        const program = ts.createProgram({
          rootNames: parsed.fileNames,
          options: parsed.options,
          projectReferences: parsed.projectReferences,
        });
        return {
          program,
          checker: program.getTypeChecker(),
          rootFiles: parsed.fileNames as string[],
          configDiagnostics: parsed.errors as Diagnostic[],
          diagnostics: (sf: SourceFile) => [
            ...program.getSyntacticDiagnostics(sf),
            ...program.getSemanticDiagnostics(sf),
          ],
        };
      },
      declaration: (node?: Declaration) => node as Syntax | undefined,
      declarationPath: (node?: Declaration) =>
        (node as Syntax | undefined)?.getSourceFile().fileName,
      unionMembers: (type: Type) => (type as Type & { types: Type[] }).types,
    };
  }
  const enums = await loadOfficial("sync");
  const ast = await loadOfficial("ast");
  const api = new enums.API({ cwd: root }) as CompilerApiBoundary;
  return {
    version: compilerSelection.version,
    enums,
    ast,
    project(config: string) {
      const snapshot = createCompilerSnapshot(api, { openProjects: [config] });
      const project = configuredProject(snapshot, config);
      if (!project) throw Error("compiler did not open " + config);
      const { program, checker } = project;
      const rootFiles = Array.isArray(project.rootFiles)
        ? project.rootFiles
        : typeof program.getRootFileNames === "function"
          ? program.getRootFileNames()
          : null;
      if (!Array.isArray(rootFiles)) {
        throw Error("compiler project does not expose rootFiles or Program.getRootFileNames");
      }
      return {
        program,
        checker,
        rootFiles: rootFiles as string[],
        configDiagnostics: [],
        diagnostics: (sf: SourceFile) => [
          ...program.getSyntacticDiagnostics(sf.fileName),
          ...program.getSemanticDiagnostics(sf.fileName),
        ],
      };
    },
    declaration: (handle?: Declaration) =>
      (handle as NodeHandle | undefined)?.resolve() as Syntax | undefined,
    declarationPath: (handle?: Declaration) => (handle as NodeHandle | undefined)?.path,
    unionMembers: (type: Type) => (type as UnionType).getTypes(),
    close: () => api.close(),
  };
}
const compiler = await openCompiler();
const { SymbolFlags, TypeFlags, SignatureKind } = compiler.enums;
const { SyntaxKind: K, NodeFlags } = compiler.ast;
const literalNames = new Map(literalKinds.map((name) => [K[name], name]));

// Browserless source-input type queries. This mode still uses only the project's official
// TypeScript compiler; it never falls back to a reimplemented checker.
if (queries) {
  const inputTypes: Record<string, unknown>[] = [];
  const inputDiagnostics: Record<string, unknown>[] = [];
  const describeInput = (
    checker: unknown,
    t: Type | undefined,
    depth: number,
    at: unknown,
  ): Shape => {
    const c = checker as {
      typeToString(type: Type): string;
      isArrayType(type: Type): boolean;
      isTupleType?: (type: Type) => boolean;
      getTypeArguments(type: Type): Type[];
      getPropertiesOfType(type: Type): {
        name: string;
        flags: number;
        declarations?: Declaration[];
      }[];
      getTypeOfSymbolAtLocation(sym: unknown, node: unknown): Type;
      getIndexInfosOfType(type: Type): unknown[];
      getSignaturesOfType(type: Type, kind: unknown): unknown[];
    };
    if (!t || depth > 6) return { kind: "unknown" };
    if (t.flags & TypeFlags.Union) {
      return {
        kind: "union",
        members: compiler
          .unionMembers(t)
          .map((member) => describeInput(checker, member, depth + 1, at)),
      };
    }
    if (t.flags & TypeFlags.Any) return { kind: "unknown", text: "any" } as Shape;
    if (t.flags & TypeFlags.Unknown) return { kind: "unknown", text: "unknown" } as Shape;
    if (t.flags & TypeFlags.Undefined) return { kind: "unknown", text: "undefined" } as Shape;
    if (t.flags & TypeFlags.Null) return { kind: "literal", value: null };
    if (t.flags & (TypeFlags.StringLiteral | TypeFlags.NumberLiteral)) {
      return { kind: "literal", value: (t as LiteralType).value };
    }
    if (t.flags & TypeFlags.BooleanLiteral) {
      return { kind: "literal", value: c.typeToString(t) === "true" };
    }
    if (t.flags & TypeFlags.Boolean) return { kind: "boolean" };
    if (t.flags & TypeFlags.String) return { kind: "string" };
    if (t.flags & TypeFlags.Number) return { kind: "number" };
    if (c.isArrayType(t)) {
      return {
        kind: "array",
        item: describeInput(checker, c.getTypeArguments(t)[0], depth + 1, at),
      };
    }
    if (t.flags & TypeFlags.Object) {
      const props = c.getPropertiesOfType(t);
      if (
        (c.isTupleType?.(t) ?? false) ||
        c.getIndexInfosOfType(t).length ||
        props.length > 64 ||
        c.getSignaturesOfType(t, SignatureKind.Call).length ||
        c.getSignaturesOfType(t, SignatureKind.Construct).length
      ) {
        return { kind: "unknown", text: c.typeToString(t) } as Shape;
      }
      const fields = [];
      for (const prop of props) {
        const propType = c.getTypeOfSymbolAtLocation(prop, at);
        fields.push({
          name: prop.name,
          optional: Boolean(prop.flags & SymbolFlags.Optional),
          shape: describeInput(checker, propType, depth + 1, at),
        });
      }
      fields.sort((a, b) => (a.name < b.name ? -1 : Number(a.name > b.name)));
      return { kind: "object", fields };
    }
    return { kind: "unknown", text: c.typeToString(t) } as Shape;
  };
  for (const scope of scopes) {
    const config = resolve(root, scope.tsconfig ?? "tsconfig.json");
    let project;
    try {
      project = compiler.project(config);
    } catch (error) {
      inputDiagnostics.push({ file: relative(root, config), message: String(error) });
      continue;
    }
    const { program, checker } = project;
    for (const [file, fileQueries] of queries) {
      const sf = program.getSourceFile(resolve(root, file));
      // Source-model locations are UTF-8 byte offsets; compiler positions are UTF-16
      // code-unit offsets. Convert before comparing ranges. This matters even in mostly
      // ASCII sources because earlier localized comments change every following offset.
      const text = sf?.getFullText() ?? "";
      const byteToPosition = (byte: number) => {
        let bytes = 0;
        let position = 0;
        while (position < text.length && bytes < byte) {
          const codePoint = text.codePointAt(position) ?? 0;
          const utf8Length =
            codePoint <= 0x7f ? 1 : codePoint <= 0x7ff ? 2 : codePoint <= 0xffff ? 3 : 4;
          if (bytes + utf8Length > byte) break;
          bytes += utf8Length;
          position += codePoint > 0xffff ? 2 : 1;
        }
        return position;
      };
      if (!sf) {
        for (const query of fileQueries) {
          inputTypes.push({ ...query, type: "unknown", shape: { kind: "unknown" } });
        }
        continue;
      }
      const found = new Map<string, Syntax>();
      const visit = (node: Syntax) => {
        const start = node.getStart(sf);
        for (const query of fileQueries) {
          if (
            start === byteToPosition(query.start) &&
            node.kind === K.Identifier &&
            !found.has(query.id)
          ) {
            found.set(query.id, node);
          }
        }
        node.forEachChild((child) => visit(child as Syntax));
      };
      visit(sf as unknown as Syntax);
      for (const query of fileQueries) {
        const target = found.get(query.id);
        const type = target ? checker.getTypeAtLocation(target) : undefined;
        inputTypes.push({
          ...query,
          type: type ? checker.typeToString(type) : "unknown",
          shape: describeInput(checker, type, 0, target),
        });
      }
    }
  }
  writeSync(
    1,
    JSON.stringify({
      status: "ok",
      compiler: compiler.version,
      inputTypes,
      diagnostics: inputDiagnostics,
    }) + "\n",
  );
  compiler.close?.();
  process.exit(0);
}
try {
  const moduleGraph = new Map<string, Set<string>>();
  const allFacts: Fact[] = [],
    allDiagnostics = [];
  for (const scope of scopes) {
    const config = resolve(root, scope.tsconfig ?? "tsconfig.json");
    const project = compiler.project(config);
    const { program, checker } = project;
    const localFiles = project.rootFiles
      .filter((f) => !f.includes("/node_modules/") && !f.endsWith(".d.ts"))
      .map((f) => relative(root, f));
    const dirs = scope.sourceDirs ?? [];
    const files = [
      ...new Set([
        ...(scope.sources ?? (dirs.length ? [] : localFiles)),
        ...localFiles.filter((file) => dirs.some((dir) => file.startsWith(dir + "/"))),
      ]),
    ].sort();
    const facts: Fact[] = [];
    const diagnostics = project.configDiagnostics.map((d) => ({
      file: relative(root, config),
      code: d.code,
    }));
    function renderedText(node: Syntax | undefined) {
      if (
        !node ||
        node.kind !== K.JsxElement ||
        node.children.length !== 1 ||
        node.children[0].kind !== K.JsxText
      )
        return null;
      return node.children[0].getText().trim() || null;
    }
    function binding(node: Syntax) {
      let sym = checker.getSymbolAtLocation(node);
      if (node.parent?.kind === K.ShorthandPropertyAssignment && node.parent.name === node) {
        const shorthand = (
          checker as { getShorthandAssignmentValueSymbol?: (node: Syntax) => typeof sym }
        ).getShorthandAssignmentValueSymbol;
        if (typeof shorthand === "function") sym = shorthand.call(checker, node.parent) ?? sym;
      }
      const decl = compiler.declaration(sym?.valueDeclaration);
      return decl && decl.getSourceFile().fileName === node.getSourceFile().fileName
        ? decl.getStart()
        : null;
    }
    function predicate(expr: Syntax) {
      if (expr.kind === K.Identifier) return { binding: binding(expr), operator: "truthy" };
      if (
        expr.kind === K.BinaryExpression &&
        expr.left.kind === K.Identifier &&
        expr.operatorToken.kind === K.EqualsEqualsEqualsToken &&
        [K.StringLiteral, K.NumericLiteral, K.TrueKeyword, K.FalseKeyword].includes(expr.right.kind)
      ) {
        const literal = checker.getTypeAtLocation(expr.right);
        const rep = shape(literal);
        if (rep.kind === "literal")
          return {
            binding: binding(expr.left),
            operator: "equals",
            value: rep.value,
          };
      }
      return null;
    }
    const shape = (t: Type | undefined, depth = 0): Shape => {
      if (!t || depth > 3) return { kind: "unknown" };
      if (t.flags & TypeFlags.Union)
        return {
          kind: "union",
          members: compiler.unionMembers(t).map((v) => shape(v, depth + 1)),
        };
      if (t.flags & (TypeFlags.StringLiteral | TypeFlags.NumberLiteral))
        return { kind: "literal", value: (t as LiteralType).value };
      if (t.flags & TypeFlags.BooleanLiteral)
        return { kind: "literal", value: checker.typeToString(t) === "true" };
      if (t.flags & TypeFlags.Null) return { kind: "literal", value: null };
      if (t.flags & TypeFlags.Boolean) return { kind: "boolean" };
      if (t.flags & TypeFlags.String) return { kind: "string" };
      if (t.flags & TypeFlags.Number) return { kind: "number" };
      if (checker.isArrayType(t))
        return {
          kind: "array",
          item: shape(checker.getTypeArguments(t)[0], depth + 1),
        };
      return { kind: "unknown" };
    };
    function symbol(node: Syntax) {
      let sym = checker.getSymbolAtLocation(node);
      if (sym && sym.flags & SymbolFlags.Alias) sym = checker.getAliasedSymbol(sym);
      return sym;
    }
    function unwrapAll(node: Syntax | undefined): Syntax | undefined {
      while (
        node &&
        [
          K.ParenthesizedExpression,
          K.AsExpression,
          K.SatisfiesExpression,
          K.NonNullExpression,
        ].includes(node.kind)
      )
        node = node.expression;
      return node;
    }
    function objectProperty(obj: Syntax | undefined, name: string) {
      return obj?.properties?.find(
        (prop) =>
          [K.PropertyAssignment, K.ShorthandPropertyAssignment, K.MethodDeclaration].includes(
            prop.kind,
          ) && propertyName(prop.name) === name,
      );
    }
    function propertyName(node: Syntax | undefined) {
      if (!node) return undefined;
      return node.kind === K.StringLiteral || node.kind === K.NumericLiteral
        ? node.text
        : (node.text ?? node.getText());
    }
    function functionValue(prop: Syntax | undefined) {
      if (!prop) return undefined;
      if ([K.ArrowFunction, K.FunctionExpression, K.MethodDeclaration].includes(prop.kind))
        return prop;
      if (prop.kind !== K.PropertyAssignment) return undefined;
      const value = unwrapAll(prop.initializer);
      return value && [K.ArrowFunction, K.FunctionExpression].includes(value.kind)
        ? value
        : undefined;
    }
    function returnedObject(fn: Syntax | undefined) {
      const body = fn?.body;
      if (!body) return undefined;
      const direct = unwrapAll(body);
      if (direct?.kind === K.ObjectLiteralExpression) return direct;
      if (body.kind !== K.Block) return undefined;
      const returns = (body.statements ?? []).filter((stmt) => stmt.kind === K.ReturnStatement);
      if (returns.length !== 1) return undefined;
      const value = unwrapAll(returns[0].expression);
      return value?.kind === K.ObjectLiteralExpression ? value : undefined;
    }
    function signatureReturnType(signature: unknown) {
      if (!signature) return undefined;
      const direct = (signature as { getReturnType?: () => Type }).getReturnType;
      if (typeof direct === "function") return direct.call(signature);
      const throughChecker = (
        checker as { getReturnTypeOfSignature?: (signature: unknown) => Type | undefined }
      ).getReturnTypeOfSignature;
      return typeof throughChecker === "function"
        ? throughChecker.call(checker, signature)
        : undefined;
    }
    function objectShape(t: Type | undefined, at: Syntax, depth = 0): Shape {
      if (!t || depth > 4) return { kind: "unknown" };
      if (t.flags & TypeFlags.Object) {
        const props = checker.getPropertiesOfType(t);
        if (
          checker.isTupleType(t) ||
          checker.getIndexInfosOfType(t).length ||
          !props.length ||
          props.length > 64 ||
          checker.getSignaturesOfType(t, SignatureKind.Call).length ||
          checker.getSignaturesOfType(t, SignatureKind.Construct).length
        )
          return { kind: "unknown" };
        const fields: { name: string; shape: Shape }[] = [];
        for (const prop of props) {
          const propType = checker.getTypeOfSymbolAtLocation(prop, at);
          if (checker.getSignaturesOfType(propType, SignatureKind.Call).length) continue;
          fields.push({
            name: prop.name,
            shape:
              propType.flags & TypeFlags.Object && !checker.isArrayType(propType)
                ? objectShape(propType, at, depth + 1)
                : shape(propType, depth + 1),
          });
        }
        fields.sort((a, b) => (a.name < b.name ? -1 : Number(a.name > b.name)));
        return fields.length ? { kind: "object", fields } : { kind: "unknown" };
      }
      return shape(t, depth);
    }
    function firstOptionKey(node: Syntax | undefined, parameter: string): string | undefined {
      if (!node) return undefined;
      if (
        node.kind === K.PropertyAccessExpression &&
        node.expression?.kind === K.Identifier &&
        node.expression.text === parameter
      )
        return node.name?.text;
      let found: string | undefined;
      node.forEachChild((child) => {
        found ??= firstOptionKey(child as Syntax, parameter);
      });
      return found;
    }
    function stateControlMap(stateFn: Syntax | undefined) {
      const parameter = stateFn?.parameters?.[0]?.name;
      const object = returnedObject(stateFn);
      if (!parameter || parameter.kind !== K.Identifier || !object) return {};
      const controls: Record<string, string> = {};
      for (const prop of object.properties ?? []) {
        if (prop.kind !== K.PropertyAssignment) continue;
        const stateKey = propertyName(prop.name);
        const optionKey = stateKey && firstOptionKey(prop.initializer, parameter.text);
        if (stateKey && optionKey) controls[stateKey] = optionKey;
      }
      return controls;
    }
    function literalAt(node: Syntax | undefined) {
      if (!node) return undefined;
      if (node.kind === K.TrueKeyword) return true;
      if (node.kind === K.FalseKeyword) return false;
      if (node.kind === K.NullKeyword) return null;
      const value = shape(checker.getTypeAtLocation(node));
      return value.kind === "literal" ? value.value : undefined;
    }
    function stateKeyAccess(node: Syntax | undefined, parameter: string) {
      const expr = unwrapAll(node);
      if (!expr || expr.kind !== K.PropertyAccessExpression) return undefined;
      const receiver = expr.expression;
      if (receiver?.kind === K.Identifier && receiver.text === parameter)
        return expr.name?.text as string | undefined;
      return undefined;
    }
    function presenceBody(fn: Syntax) {
      const body = fn.body;
      if (!body) return undefined;
      if (body.kind !== K.Block) return unwrapAll(body);
      const returns = (body.statements ?? []).filter((stmt) => stmt.kind === K.ReturnStatement);
      return returns.length === 1 ? unwrapAll(returns[0].expression) : undefined;
    }
    function presenceObservation(fn: Syntax) {
      const parameter = fn.parameters?.[0]?.name;
      const expr = presenceBody(fn);
      if (!parameter || parameter.kind !== K.Identifier) return {};
      if (!expr) return { parameter: parameter.text };
      const left = stateKeyAccess(expr.left, parameter.text);
      const right = stateKeyAccess(expr.right, parameter.text);
      return {
        parameter: parameter.text,
        body: {
          key: stateKeyAccess(expr, parameter.text),
          unary: expr.kind === K.PrefixUnaryExpression && K[expr.operator],
          operand: stateKeyAccess(expr.operand, parameter.text),
          binary: expr.kind === K.BinaryExpression && K[expr.operatorToken.kind],
          left,
          right,
          leftLiteral: right ? literalAt(expr.left) : undefined,
          rightLiteral: left ? literalAt(expr.right) : undefined,
        },
      };
    }
    function primitiveFact(call: Syntax, sf: SourceFile, filename: string, packageName: string) {
      const start = call.getStart(sf);
      const base = {
        file: filename,
        owner: "(module)",
        start,
        end: call.end,
        line: sf.getLineAndCharacterOfPosition(start).line + 1,
      };
      const definition = unwrapAll(call.arguments[0]);
      const nameProp = definition && objectProperty(definition, "name");
      const nameInitial =
        nameProp && nameProp.kind === K.PropertyAssignment
          ? unwrapAll(nameProp.initializer)
          : undefined;
      const primitiveName =
        nameInitial && nameInitial.kind === K.StringLiteral && nameInitial.text.length > 0
          ? nameInitial.text
          : undefined;
      const stateFn = functionValue(definition && objectProperty(definition, "state"));
      let stateShape: Shape | undefined;
      if (stateFn) {
        const fnType = checker.getTypeAtLocation(stateFn);
        const signature = fnType && checker.getSignaturesOfType(fnType, SignatureKind.Call)[0];
        stateShape = objectShape(signatureReturnType(signature), stateFn);
      }
      const slotsFn = functionValue(definition && objectProperty(definition, "slots"));
      const slotsObject = returnedObject(slotsFn);
      const entries = slotsObject?.properties?.map((prop) => {
        if (prop.kind !== K.PropertyAssignment) return {};
        const call = unwrapAll(prop.initializer);
        const argument = unwrapAll(call?.arguments?.[0]);
        const present = argument && objectProperty(argument, "present");
        const fn = functionValue(present);
        const start = prop.getStart(sf);
        return {
          name: propertyName(prop.name),
          start,
          end: prop.end,
          line: sf.getLineAndCharacterOfPosition(start).line + 1,
          call: call?.kind === K.CallExpression,
          object: argument?.kind === K.ObjectLiteralExpression,
          present: fn ? presenceObservation(fn) : present ? null : undefined,
        };
      });
      return {
        ...base,
        kind: "primitiveObservation",
        package: packageName,
        primitive: primitiveName,
        site: {
          object: definition?.kind === K.ObjectLiteralExpression,
          shape: stateShape,
          controls: Object.entries(stateControlMap(stateFn)),
          entries,
        },
      } as Fact;
    }
    function primitiveReference(call: Syntax) {
      const adapterCallee = symbol(call.expression?.name ?? call.expression);
      const adapterPath = compiler.declarationPath(adapterCallee?.declarations?.[0]) ?? "";
      if (
        adapterCallee?.name !== "usePrimitive" ||
        !adapterPath.includes("/node_modules/@ui-sdk/react/")
      )
        return undefined;
      const expr = call.arguments[0];
      if (!expr || expr.kind !== K.Identifier) return undefined;
      const decl = compiler.declaration(symbol(expr)?.valueDeclaration);
      if (!decl) return undefined;
      const init = decl.initializer;
      if (decl.kind !== K.VariableDeclaration || !init || init.kind !== K.CallExpression)
        return undefined;
      const callee = symbol(init.expression?.name ?? init.expression);
      const path = compiler.declarationPath(callee?.declarations?.[0]) ?? "";
      const primitiveRule = rules.find(
        (rule) =>
          rule.kind === "primitive" &&
          callee?.name === rule.symbol &&
          (path.includes("/node_modules/" + rule.package + "/") ||
            path.includes("/node_modules/@types/" + rule.package + "/")),
      );
      if (!primitiveRule) return undefined;
      const declSf = decl.getSourceFile();
      const file = relative(root, declSf.fileName).split(sep).join("/");
      if (file.startsWith("..")) return undefined;
      return `${file}#${init.getStart(declSf)}:${init.end}:primitive`;
    }
    function primitiveOptions(obj: Syntax | undefined) {
      const object = unwrapAll(obj);
      if (!object || object.kind !== K.ObjectLiteralExpression) return {};
      const options: Record<string, { binding: number }> = {};
      for (const prop of object.properties ?? []) {
        const name = propertyName(prop.name);
        const value =
          prop.kind === K.PropertyAssignment
            ? unwrapAll(prop.initializer)
            : prop.kind === K.ShorthandPropertyAssignment
              ? prop.name
              : undefined;
        const at = value && value.kind === K.Identifier ? binding(value) : null;
        if (name && at !== null && at !== undefined) options[name] = { binding: at };
      }
      return options;
    }
    // Bind the JSON decoder to the fetch that produced its Response.
    function unwrap(node: Syntax | undefined): Syntax | undefined {
      while (node && [K.ParenthesizedExpression, K.AwaitExpression].includes(node.kind))
        node = node.expression;
      return node;
    }
    function responseContract(call: Syntax) {
      const access = call.expression;
      if (access.name?.text !== "json" || call.arguments.length) return;
      let request = unwrap(access.expression);
      if (request && request.kind === K.Identifier) {
        const decl = compiler.declaration(symbol(request)?.valueDeclaration);
        if (!decl || decl.kind !== K.VariableDeclaration || !(decl.parent.flags & NodeFlags.Const))
          return;
        request = unwrap(decl.initializer);
      }
      if (!request || request.kind !== K.CallExpression || request.arguments.length !== 1) return;
      const fetchSymbol = symbol(request.expression.name ?? request.expression);
      if (
        fetchSymbol?.name !== "fetch" ||
        !fetchSymbol.declarations?.some((d: Declaration) =>
          compiler.declarationPath(d)?.endsWith("/lib.dom.d.ts"),
        )
      )
        return;
      const url = request.arguments[0];
      if (url.kind !== K.StringLiteral || !/^\/(?!\/)/.test(url.text) || /[\\#]/.test(url.text))
        return;
      let result = call;
      while ([K.AwaitExpression, K.ParenthesizedExpression].includes(result.parent.kind))
        result = result.parent;
      let annotation;
      if (
        [K.AsExpression, K.TypeAssertionExpression, K.VariableDeclaration].includes(
          result.parent.kind,
        )
      )
        annotation = result.parent.type;
      let type = annotation && checker.getTypeFromTypeNode(annotation);
      if (!annotation && result.parent.kind === K.ReturnStatement) {
        let fn = result.parent.parent;
        while (
          fn &&
          ![
            K.FunctionDeclaration,
            K.ArrowFunction,
            K.MethodDeclaration,
            K.FunctionExpression,
          ].includes(fn.kind)
        )
          fn = fn.parent;
        const ret = fn?.type && checker.getTypeFromTypeNode(fn.type);
        if (ret?.getSymbol()?.name === "Promise") type = checker.getTypeArguments(ret)[0];
      }
      let budget = 180;
      function describe(t: Type | undefined, depth: number): Shape {
        if (!t || --budget < 0 || depth > 9) return { kind: "unknown" };
        if (t.flags & TypeFlags.Union)
          return {
            kind: "union",
            members: compiler.unionMembers(t).map((x) => describe(x, depth + 1)),
          };
        if (checker.isArrayType(t))
          return {
            kind: "array",
            item: describe(checker.getTypeArguments(t)[0], depth + 1),
          };
        if (t.flags & TypeFlags.Object) {
          const props = checker.getPropertiesOfType(t);
          if (
            checker.isTupleType(t) ||
            checker.getIndexInfosOfType(t).length ||
            !props.length ||
            props.length > 48 ||
            checker.getSignaturesOfType(t, SignatureKind.Call).length ||
            checker.getSignaturesOfType(t, SignatureKind.Construct).length
          )
            return { kind: "unknown" };
          const fields = [];
          for (const p of props) {
            if (p.flags & SymbolFlags.Optional) continue;
            const decl = compiler.declaration(p.declarations?.[0]);
            if (
              !decl ||
              ![K.PropertySignature, K.PropertyDeclaration, K.PropertyAssignment].includes(
                decl.kind,
              )
            )
              return { kind: "unknown" };
            fields.push({
              name: p.name,
              shape: describe(checker.getTypeOfSymbolAtLocation(p, call), depth + 1),
            });
          }
          fields.sort((a, b) => (a.name < b.name ? -1 : Number(a.name > b.name)));
          return { kind: "object", fields };
        }
        return shape(t);
      }
      return { path: url.text, shape: describe(type, 0) };
    }
    for (const filename of files) {
      const normFile = filename.split(sep).join("/");
      let deps = moduleGraph.get(normFile);
      if (!deps) {
        deps = new Set();
        moduleGraph.set(normFile, deps);
      }
      const recordDep = (declPath?: string) => {
        if (!declPath || declPath.includes("/node_modules/")) return;
        const target = relative(root, declPath).split(sep).join("/");
        if (target && target !== normFile && target !== ".." && !target.startsWith("../")) {
          deps.add(target);
        }
      };
      const sf = program.getSourceFile(resolve(root, filename));
      if (!sf) throw Error("not in compiler project: " + filename);
      for (const d of project.diagnostics(sf)) diagnostics.push({ file: filename, code: d.code });
      function walk(n: Syntax, owner: string) {
        const modSpec = n.moduleSpecifier;
        if (
          (n.kind === K.ImportDeclaration || n.kind === K.ExportDeclaration) &&
          modSpec &&
          modSpec.kind === K.StringLiteral
        ) {
          const modSym = symbol(modSpec);
          recordDep(compiler.declarationPath(modSym?.declarations?.[0]));
        }
        if ((n.kind === K.FunctionDeclaration || n.kind === K.MethodDeclaration) && n.name)
          owner = n.name.getText();
        if (n.kind === K.ArrowFunction && n.parent.kind === K.VariableDeclaration)
          owner = n.parent.name.getText();
        const start = n.getStart(sf);
        const base = {
          file: filename,
          owner,
          start,
          end: n.end,
          line: sf.getLineAndCharacterOfPosition(start).line + 1,
        };
        const jsxGuard =
          n.kind === K.BinaryExpression &&
          n.parent.kind === K.JsxExpression &&
          [K.AmpersandAmpersandToken, K.BarBarToken].includes(n.operatorToken.kind);
        if (n.kind === K.IfStatement || n.kind === K.ConditionalExpression || jsxGuard) {
          const expr = jsxGuard ? n.left : (n.expression ?? n.condition);
          const span = (node: Syntax) => [node.getStart(sf), node.end];
          const showRight = jsxGuard && n.operatorToken.kind === K.AmpersandAmpersandToken;
          facts.push({
            ...base,
            kind: "branch",
            label: expr.getText(),
            predicate: predicate(expr),
            textWhenTrue: renderedText(showRight ? n.right : n.whenTrue),
            textWhenFalse: renderedText(jsxGuard && !showRight ? n.right : n.whenFalse),
            condition: span(expr),
            arms: jsxGuard
              ? { kind: "logical", right: span(n.right), and: showRight }
              : n.kind === K.IfStatement
                ? {
                    kind: "if",
                    yes: span(n.thenStatement),
                    no: n.elseStatement ? span(n.elseStatement) : null,
                  }
                : {
                    kind: "conditional",
                    yes: span(n.whenTrue),
                    no: span(n.whenFalse),
                  },
          });
        }
        if (n.kind === K.JsxOpeningElement || n.kind === K.JsxSelfClosingElement) {
          const sym = symbol(n.tagName);
          const decl = sym?.valueDeclaration;
          const declPath = compiler.declarationPath(decl);
          recordDep(declPath);
          if (declPath && !declPath.includes("/node_modules/"))
            facts.push({
              ...base,
              kind: "renders",
              label: sym.name,
              target: relative(root, declPath).split(sep).join("/"),
            });
        }
        if (n.kind === K.CallExpression) {
          const contract = responseContract(n);
          if (contract)
            facts.push({
              ...base,
              kind: "httpResponse",
              label: contract.path,
              ...contract,
            });
          const fn = n.expression;
          // Framework-agnostic standard Web URLSearchParams (.get("key") / .has("key")).
          if (
            fn.kind === K.PropertyAccessExpression &&
            (fn.name?.text === "get" || fn.name?.text === "has") &&
            n.arguments[0]?.kind === K.StringLiteral &&
            n.arguments[0].text.length > 0
          ) {
            const recvType = checker.getTypeAtLocation(fn.expression);
            const recvName = recvType?.getSymbol()?.name;
            if (recvName === "URLSearchParams") {
              const isPresence = fn.name.text === "has";
              // Recognize inline literal comparisons like `params.get("view") === "diff"`
              // without attributing the outer boolean comparison result to the query key.
              const parentBin =
                !isPresence &&
                n.parent?.kind === K.BinaryExpression &&
                (n.parent.operatorToken.kind === K.EqualsEqualsEqualsToken ||
                  n.parent.operatorToken.kind === K.ExclamationEqualsEqualsToken)
                  ? n.parent
                  : undefined;
              const comparedLit = parentBin
                ? parentBin.left === n
                  ? parentBin.right
                  : parentBin.left
                : undefined;
              if (
                comparedLit &&
                (comparedLit.kind === K.StringLiteral || comparedLit.kind === K.NumericLiteral)
              ) {
                const litType = checker.getTypeAtLocation(comparedLit);
                const litShape = shape(litType);
                if (litShape.kind === "literal") {
                  facts.push({
                    ...base,
                    kind: "searchParam",
                    label: n.arguments[0].text,
                    presence: false,
                    optional: true,
                    binding: null,
                    type: litType ? checker.typeToString(litType) : "unknown",
                    shape: litShape,
                  });
                }
              } else {
                let holder: Syntax | undefined = n.parent;
                while (
                  holder &&
                  ([K.AsExpression, K.ParenthesizedExpression, K.NonNullExpression].includes(
                    holder.kind,
                  ) ||
                    (holder.kind === K.BinaryExpression &&
                      [K.QuestionQuestionToken, K.BarBarToken].includes(holder.operatorToken.kind)))
                ) {
                  holder = holder.parent;
                }
                const varDecl = holder?.kind === K.VariableDeclaration ? holder : undefined;
                const targetNode = varDecl?.name ?? n;
                const t = checker.getTypeAtLocation(targetNode);
                facts.push({
                  ...base,
                  kind: "searchParam",
                  label: n.arguments[0].text,
                  presence: isPresence,
                  optional: true,
                  binding: varDecl?.name ? binding(varDecl.name) : null,
                  type: t ? checker.typeToString(t) : "unknown",
                  shape: isPresence ? { kind: "boolean" } : shape(t),
                });
              }
            }
          }
          const sym = symbol(fn.name ?? fn);
          const path = compiler.declarationPath(sym?.declarations?.[0]) ?? "";
          const rule = rules.find(
            (r) =>
              sym?.name === r.symbol &&
              (path.includes("/node_modules/" + r.package + "/") ||
                path.includes("/node_modules/@types/" + r.package + "/")),
          );
          const primitiveTarget = primitiveReference(n);
          if (primitiveTarget) {
            facts.push({
              ...base,
              kind: "primitiveInstance",
              label: n.arguments[0].getText(),
              primitive: primitiveTarget,
              options: Object.entries(primitiveOptions(n.arguments[1])),
            });
          }
          if (rule?.kind === "primitive") {
            facts.push(primitiveFact(n, sf, filename, rule.package));
          } else if (
            rule?.kind === "slot" &&
            n.parent.kind === K.VariableDeclaration &&
            n.parent.name.elements?.[0]?.name
          ) {
            const name = n.parent.name.elements[0].name;
            const t = checker.getTypeAtLocation(name);
            const stmt = n.parent.parent.parent;
            facts.push({
              ...base,
              kind: "slot",
              statementStart: stmt.getStart(sf),
              ownerBlock:
                name.kind === K.Identifier &&
                stmt.parent.kind === K.Block &&
                [
                  K.FunctionDeclaration,
                  K.FunctionExpression,
                  K.ArrowFunction,
                  K.MethodDeclaration,
                ].includes(stmt.parent.parent.kind)
                  ? stmt.parent.getStart(sf)
                  : null,
              binding: binding(name),
              setter:
                n.parent.name.elements[1]?.name?.kind === K.Identifier
                  ? n.parent.name.elements[1].name.getText()
                  : null,
              label: name.getText(),
              type: t ? checker.typeToString(t) : "unknown",
              shape: shape(t),
              init:
                n.arguments.length === 1 ? [n.arguments[0].getStart(sf), n.arguments[0].end] : null,
              after:
                stmt.kind === K.VariableStatement && stmt.parent.kind === K.Block ? stmt.end : null,
            });
          } else if (rule?.kind === "query") {
            const t = checker.getTypeAtLocation(n);
            const prop = t && checker.getPropertyOfType(t, "data");
            facts.push({
              ...base,
              kind: rule.kind,
              label: sym.name,
              shape: prop ? shape(checker.getTypeOfSymbolAtLocation(prop, n)) : { kind: "unknown" },
            });
          } else if (rule?.kind === "store" || rule?.kind === "machine" || rule?.kind === "form") {
            const t = checker.getTypeAtLocation(n);
            const props = t ? checker.getPropertiesOfType(t) : [];
            const fields = [];
            if (props.length > 0 && props.length <= 32) {
              for (const prop of props) {
                const propType = checker.getTypeOfSymbolAtLocation(prop, n);
                if (checker.getSignaturesOfType(propType, SignatureKind.Call).length) continue;
                fields.push({
                  name: prop.name,
                  type: propType ? checker.typeToString(propType) : "unknown",
                  shape: shape(propType),
                });
              }
            }
            facts.push({
              ...base,
              kind: rule.kind,
              package: rule.package,
              label:
                n.parent.kind === K.VariableDeclaration && n.parent.name.kind === K.Identifier
                  ? n.parent.name.getText()
                  : sym.name,
              type: t ? checker.typeToString(t) : "unknown",
              shape: shape(t),
              fields,
            });
          } else if (rule?.kind === "search") {
            const t = checker.getTypeAtLocation(n);
            const props = t ? checker.getPropertiesOfType(t) : [];
            if (props.length > 0 && props.length <= 32) {
              for (const prop of props) {
                const propType = checker.getTypeOfSymbolAtLocation(prop, n);
                if (checker.getSignaturesOfType(propType, SignatureKind.Call).length) continue;
                facts.push({
                  ...base,
                  kind: "searchParam",
                  label: prop.name,
                  presence: false,
                  optional: Boolean(prop.flags & SymbolFlags.Optional),
                  binding: null,
                  type: propType ? checker.typeToString(propType) : "unknown",
                  shape: shape(propType),
                });
              }
            }
          } else if (rule)
            facts.push({
              ...base,
              kind: rule.kind,
              label:
                rule.kind === "route" && n.arguments[0]?.kind === K.StringLiteral
                  ? n.arguments[0].text
                  : sym.name,
            });
        } else if (n.kind === K.JsxOpeningElement || n.kind === K.JsxSelfClosingElement) {
          const tagNode = n.tagName;
          const tagText = tagNode ? tagNode.getText() : "";
          const tagSym = tagNode ? symbol(tagNode.name ?? tagNode) : null;
          const tagPath = compiler.declarationPath(tagSym?.declarations?.[0]) ?? "";
          const requested = controlSymbols.includes(tagSym?.name ?? "");
          const observations = [];
          for (const attr of n.attributes?.properties ?? []) {
            if (attr.kind !== K.JsxAttribute || !attr.name) continue;
            const name = attr.name.getText();
            if (!attributes.includes(name)) continue;
            const init = attr.initializer;
            const expr = init?.kind === K.JsxExpression ? init.expression : undefined;
            const value = init?.kind === K.JsxExpression ? expr : init;
            let inner = value;
            while (inner && inner.kind === K.ParenthesizedExpression && inner.expression) {
              inner = inner.expression;
            }
            const syntax = inner && literalNames.get(inner.kind);
            const type = value && (requested || (expr && !syntax))
              ? checker.getTypeAtLocation(value)
              : undefined;
            observations.push({
              name,
              expr: expr && [expr.getStart(sf), expr.end],
              syntax,
              literal: value && value.kind === K.StringLiteral ? value.text : undefined,
              type: type && checker.typeToString(type),
              shape: type && shape(type),
            });
          }
          if (requested || observations.length) {
            facts.push({
              ...base,
              kind: "jsxObservation",
              site: {
                tag: tagText,
                tagEnd: tagNode?.end,
                symbol: tagSym?.name,
                declaration: tagPath,
                attributes: observations,
              },
            });
          }
        }
        n.forEachChild((child) => {
          walk(child as Syntax, owner);
        });
      }
      walk(sf, "(module)");
    }
    allFacts.push(...facts);
    allDiagnostics.push(...diagnostics);
  }
  console.log(
    JSON.stringify({
      moduleGraph: Object.fromEntries([...moduleGraph].map(([file, deps]) => [file, [...deps]])),
      compiler: compiler.version,
      diagnostics: allDiagnostics,
      facts: allFacts,
    }),
  );
} finally {
  compiler.close?.();
}
