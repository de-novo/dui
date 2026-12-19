// Long-lived official-compiler semantic service for schema-v1 slot overlays.
// The service is JSON-lines over stdin/stdout. It never executes project code and
// all type answers come from the project's installed TypeScript 7 compiler.
import { spawnSync } from "node:child_process";
import { readFileSync, statSync, writeSync } from "node:fs";
import { createRequire } from "node:module";
import { isAbsolute, join, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import readline from "node:readline";

const [rootArgument, tsconfigArgument] = process.argv.slice(2);
if (!rootArgument) {
  process.stderr.write("semantic-service requires a project root\n");
  process.exit(2);
}
const root = resolve(rootArgument);
const tsconfig = resolve(root, tsconfigArgument || "tsconfig.json");
const require = createRequire(join(root, "package.json"));
const PROTOCOL = 1;

function send(value) {
  writeSync(1, JSON.stringify(value) + "\n");
}

function failBoot(reason, extra = {}) {
  send({
    status: "unavailable",
    protocol: PROTOCOL,
    reason,
    memoryBytes: memoryBytes(),
    ...extra,
  });
}

function typeScriptApiSpecifier(part) {
  const exportsMap = compilerPackage?.exports;
  if (!exportsMap || typeof exportsMap !== "object") return null;
  if (Object.prototype.hasOwnProperty.call(exportsMap, `./${part}`)) return `typescript/${part}`;
  if (Object.prototype.hasOwnProperty.call(exportsMap, `./unstable/${part}`)) {
    return `typescript/unstable/${part}`;
  }
  return null;
}

function typeScriptApiDisplayName(part, specifier) {
  return specifier ?? `typescript/${part} or typescript/unstable/${part}`;
}

function prototypeMethodPresent(prototype, name) {
  for (let current = prototype; current; current = Object.getPrototypeOf(current)) {
    const descriptor = Object.getOwnPropertyDescriptor(current, name);
    if (descriptor) return typeof descriptor.value === "function" || typeof descriptor.get === "function";
  }
  return false;
}

async function importProjectExport(part) {
  const specifier = typeScriptApiSpecifier(part);
  if (!specifier) return { module: null, specifier: null };
  try {
    const resolved = require.resolve(specifier);
    return { module: await import(pathToFileURL(resolved).href), specifier };
  } catch {
    return { module: null, specifier };
  }
}

function stableTypeScriptSeven(version) {
  const parts = typeof version === "string" ? version.split(".") : [];
  return (
    parts.length === 3 &&
    parts[0] === "7" &&
    parts.slice(1).every((part) => /^(0|[1-9]\d*)$/.test(part))
  );
}

let cachedMemory = { value: 0, at: 0 };

function memoryBytes(force = false) {
  const now = Date.now();
  if (!force && cachedMemory.value > 0 && now - cachedMemory.at < 500) {
    return cachedMemory.value;
  }
  let total = process.memoryUsage().rss;
  if (process.platform === "win32") {
    cachedMemory = { value: total, at: now };
    return total;
  }
  const ps = spawnSync("ps", ["-eo", "pid=,ppid=,rss="], {
    encoding: "utf8",
    timeout: 1000,
  });
  if (ps.error || ps.status !== 0) {
    cachedMemory = { value: total, at: now };
    return total;
  }
  const children = new Map();
  for (const line of ps.stdout.split("\n")) {
    const match = line.trim().match(/^(\d+)\s+(\d+)\s+(\d+)$/);
    if (!match) continue;
    const [, pid, ppid, rss] = match;
    const rows = children.get(ppid) ?? [];
    rows.push({ pid, rss: Number(rss) * 1024 });
    children.set(ppid, rows);
  }
  const stack = [...(children.get(String(process.pid)) ?? [])];
  const seen = new Set();
  while (stack.length) {
    const child = stack.pop();
    if (!child || seen.has(child.pid)) continue;
    seen.add(child.pid);
    total += child.rss;
    stack.push(...(children.get(child.pid) ?? []));
  }
  cachedMemory = { value: total, at: now };
  return total;
}

function packageVersion() {
  try {
    return require("typescript/package.json");
  } catch {
    return null;
  }
}

const compilerPackage = packageVersion();
const version = compilerPackage?.version;
const syncExport = await importProjectExport("sync");
const astExport = await importProjectExport("ast");
const sync = syncExport.module;
const ast = astExport.module;
const syncExportName = typeScriptApiDisplayName("sync", syncExport.specifier);
const astExportName = typeScriptApiDisplayName("ast", astExport.specifier);
const capabilities = [];
function capability(name, present) {
  if (present) capabilities.push(name);
  return present;
}
const apiPrototype = sync?.API?.prototype;
const hasCreateSnapshot = prototypeMethodPresent(apiPrototype, "createSnapshot");
const hasUpdateSnapshot = prototypeMethodPresent(apiPrototype, "updateSnapshot");
const snapshotCapability = hasCreateSnapshot
  ? "API.createSnapshot"
  : hasUpdateSnapshot
    ? "API.updateSnapshot"
    : "API.createSnapshot or API.updateSnapshot";
const checkerPrototype = sync?.Checker?.prototype;
const programPrototype = sync?.Program?.prototype;
const missing = [];
for (const [name, present] of [
  [syncExportName, Boolean(sync?.API)],
  [snapshotCapability, hasCreateSnapshot || hasUpdateSnapshot],
  ["Checker.getTypeAtPosition", prototypeMethodPresent(checkerPrototype, "getTypeAtPosition")],
  ["Checker.getTypeOfSymbol", prototypeMethodPresent(checkerPrototype, "getTypeOfSymbol")],
  ["Checker.typeToString", prototypeMethodPresent(checkerPrototype, "typeToString")],
  ["Checker.getPropertiesOfType", prototypeMethodPresent(checkerPrototype, "getPropertiesOfType")],
  ["Checker.getIndexInfosOfType", prototypeMethodPresent(checkerPrototype, "getIndexInfosOfType")],
  ["Checker.getSignaturesOfType", prototypeMethodPresent(checkerPrototype, "getSignaturesOfType")],
  ["Checker.isArrayType", prototypeMethodPresent(checkerPrototype, "isArrayType")],
  ["Checker.getTypeArguments", prototypeMethodPresent(checkerPrototype, "getTypeArguments")],
]) {
  if (!capability(name, present)) missing.push(name);
}
for (const [name, present] of [
  [astExportName, Boolean(ast?.SyntaxKind)],
  ["Program.getSourceFile", prototypeMethodPresent(programPrototype, "getSourceFile")],
  ["Program.getSourceFileNames", prototypeMethodPresent(programPrototype, "getSourceFileNames")],
  ["Program.getSyntacticDiagnostics", prototypeMethodPresent(programPrototype, "getSyntacticDiagnostics")],
  ["Checker.getSymbolAtLocation", prototypeMethodPresent(checkerPrototype, "getSymbolAtLocation")],
  ["Checker.getAliasedSymbol", prototypeMethodPresent(checkerPrototype, "getAliasedSymbol")],
  ["Checker.isUnknownSymbol", prototypeMethodPresent(checkerPrototype, "isUnknownSymbol")],
  ["Checker.getExportsOfModule", prototypeMethodPresent(checkerPrototype, "getExportsOfModule")],
  [
    "Checker.getImmediateAliasedSymbol",
    prototypeMethodPresent(checkerPrototype, "getImmediateAliasedSymbol"),
  ],
]) {
  if (!capability(name, present)) missing.push(name);
}

let api = null;
let snapshot = null;
let project = null;
let closed = false;
let unavailable = null;
if (compilerPackage?.name !== "typescript" || !stableTypeScriptSeven(version)) {
  unavailable = `project requires official stable TypeScript 7.x; found ${version || "unavailable"}`;
} else if (missing.length) {
  unavailable = `installed TypeScript does not expose ${missing.join(", ")}`;
} else {
  try {
    api = new sync.API({ cwd: root });
  } catch (error) {
    unavailable = `compiler service did not start: ${String(error)}`;
  }
}

if (unavailable) {
  failBoot(unavailable, { compiler: version ?? null, capabilities });
} else {
  send({
    status: "ready",
    protocol: PROTOCOL,
    compiler: version,
    capabilities,
    memoryBytes: memoryBytes(),
  });
}

const { SymbolFlags, TypeFlags, SignatureKind } = sync ?? {};
const SyntaxKind = ast?.SyntaxKind;
const NodeFlags = ast?.NodeFlags;
const fileDataCache = new Map();
const openedExtraFiles = new Set();
const programFileNamesCache = new WeakMap();

function conversionForText(text) {
  const bytesAt = new Uint32Array(text.length + 1);
  let bytes = 0;
  let position = 0;
  while (position < text.length) {
    bytesAt[position] = bytes;
    const codePoint = text.codePointAt(position) ?? 0;
    bytes += codePoint <= 0x7f ? 1 : codePoint <= 0x7ff ? 2 : codePoint <= 0xffff ? 3 : 4;
    position += codePoint > 0xffff ? 2 : 1;
  }
  bytesAt[text.length] = bytes;
  return bytesAt;
}

function fileData(file) {
  let stat;
  try {
    stat = statSync(file, { bigint: true });
  } catch {
    return null;
  }
  const key = `${stat.mtimeNs}:${stat.size}`;
  const cached = fileDataCache.get(file);
  if (cached?.key === key) return cached;
  let buffer;
  try {
    buffer = readFileSync(file);
  } catch {
    return null;
  }
  const text = buffer.toString("utf8");
  const data = { key, buffer, text, bytesAt: conversionForText(text) };
  fileDataCache.set(file, data);
  return data;
}

function byteToPosition(data, byte) {
  const { bytesAt } = data;
  let low = 0;
  let high = bytesAt.length - 1;
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (bytesAt[middle] <= byte) low = middle;
    else high = middle - 1;
  }
  return low;
}

function identifierPart(codePoint) {
  return /[$\p{ID_Continue}]/u.test(String.fromCodePoint(codePoint));
}

function isIdentifierText(text) {
  return /^[$\p{ID_Start}][_$\p{ID_Continue}]*$/u.test(text);
}

function nameOffsetInRange(text, name) {
  if (typeof name !== "string" || !name) return -1;
  let at = text.indexOf(name);
  while (at >= 0) {
    const before = at > 0 ? text.codePointAt(at - 1) : 0;
    const afterAt = at + name.length;
    const after = afterAt < text.length ? text.codePointAt(afterAt) : 0;
    if ((!at || !identifierPart(before)) && (!after || !identifierPart(after))) return at;
    at = text.indexOf(name, at + 1);
  }
  return -1;
}

function rangeData(data, query) {
  const range = data.buffer.subarray(query.start, query.end).toString("utf8");
  const nameOffset = nameOffsetInRange(range, query.name);
  const byteOffset =
    nameOffset >= 0
      ? query.start + Buffer.byteLength(range.slice(0, nameOffset), "utf8")
      : query.start;
  return { range, nameOffset, byteOffset };
}

function createCompilerSnapshot(params) {
  if (typeof api?.createSnapshot === "function") return api.createSnapshot(params);
  if (typeof api?.updateSnapshot === "function") return api.updateSnapshot(params);
  throw Error("compiler API does not expose createSnapshot or updateSnapshot");
}

function fileNotificationsFromChanges(changes) {
  if (changes?.invalidateAll === true) return { invalidateAll: true };
  const notifications = {};
  for (const key of ["changed", "created", "deleted"]) {
    if (Array.isArray(changes?.[key])) notifications[key] = changes[key];
  }
  return notifications;
}

function updateCompilerSnapshot(params) {
  if (snapshot && typeof snapshot.update === "function") {
    const { fileChanges, ...rest } = params ?? {};
    const updateParams = { ...rest };
    if (fileChanges) {
      updateParams.fileNotifications = fileNotificationsFromChanges(fileChanges);
      if (updateParams.ensurePrograms === undefined) updateParams.ensurePrograms = true;
    }
    return snapshot.update(updateParams);
  }
  if (typeof api?.createSnapshot === "function") {
    throw Error("compiler snapshot does not expose update");
  }
  if (typeof api?.updateSnapshot === "function") return api.updateSnapshot(params);
  throw Error("compiler API does not expose createSnapshot or updateSnapshot");
}

function configuredProject(snapshotValue, config) {
  if (typeof snapshotValue?.getConfiguredProject === "function") {
    return snapshotValue.getConfiguredProject(config);
  }
  if (typeof snapshotValue?.getProject === "function") return snapshotValue.getProject(config);
  throw Error("compiler snapshot does not expose getConfiguredProject or getProject");
}

function openProject(fileChanges, invalidateAll) {
  if (!api) throw Error("compiler service unavailable");
  if (project && !fileChanges?.length && !invalidateAll) return project;
  const params = project
    ? invalidateAll
      ? { fileChanges: { invalidateAll: true } }
      : { fileChanges: { changed: fileChanges ?? [] } }
    : { openProjects: [tsconfig] };
  const next = project ? updateCompilerSnapshot(params) : createCompilerSnapshot(params);
  const nextProject = configuredProject(next, tsconfig);
  if (!nextProject) throw Error("compiler did not open " + tsconfig);
  if (snapshot && snapshot !== next && typeof snapshot.dispose === "function") snapshot.dispose();
  snapshot = next;
  project = nextProject;
  return project;
}

function describeType(checker, type, depth, at, path) {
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

function propertyTypeOf(checker, type, name) {
  if (!type || !(type.flags & TypeFlags.Object) || typeof name !== "string" || !name)
    return undefined;
  const property = checker.getPropertiesOfType(type).find((candidate) => candidate.name === name);
  if (!property || typeof checker.getTypeOfSymbol !== "function") return undefined;
  try {
    return checker.getTypeOfSymbol(property);
  } catch {
    return undefined;
  }
}

function typeAtPositions(checker, file, positions) {
  try {
    return checker.getTypeAtPosition(file, positions);
  } catch {
    return positions.map((position) => {
      try {
        return checker.getTypeAtPosition(file, position);
      } catch {
        return undefined;
      }
    });
  }
}

function queryTypes(request) {
  const open = openProject(
    Array.isArray(request.fileChanges)
      ? request.fileChanges.map((file) => resolve(root, file))
      : [],
    request.invalidateAll === true,
  );
  const { checker } = open;
  const queries = (Array.isArray(request.queries) ? request.queries : [])
    .filter(
      (query) =>
        typeof query?.id === "string" &&
        typeof query.file === "string" &&
        Number.isFinite(query.start) &&
        Number.isFinite(query.end),
    )
    .slice(0, 2048);
  const byFile = new Map();
  for (const query of queries) {
    const file = resolve(root, query.file);
    const rows = byFile.get(file) ?? [];
    rows.push(query);
    byFile.set(file, rows);
  }
  const inputTypes = [];
  for (const [file, fileQueries] of [...byFile.entries()].sort()) {
    const data = fileData(file);
    if (!data) {
      for (const query of fileQueries) {
        inputTypes.push({
          ...query,
          type: "unknown",
          shape: { kind: "unknown" },
          evidence: "unavailable",
          targetIdentifier: false,
        });
      }
      continue;
    }
    const positioned = fileQueries.map((query) => {
      const range = rangeData(data, query);
      return {
        query,
        range,
        position: byteToPosition(data, range.byteOffset),
      };
    });
    const types = typeAtPositions(
      checker,
      file,
      positioned.map((row) => row.position),
    );
    for (const [index, row] of positioned.entries()) {
      const { query, range } = row;
      let type = types[index];
      const directBinding =
        range.nameOffset >= 0 || (typeof query.name !== "string" && isIdentifierText(range.range));
      if (query.slotKind === "prop" && !directBinding) {
        type = propertyTypeOf(checker, type, query.name) ?? type;
      }
      inputTypes.push({
        ...query,
        type: type ? checker.typeToString(type) : "unknown",
        shape: type ? describeType(checker, type, 0, undefined, new Set()) : { kind: "unknown" },
        evidence: type ? "checked" : "unavailable",
        targetIdentifier: directBinding,
      });
    }
  }
  return inputTypes;
}

function lookupProgramFileName(program, canonicalPath) {
  let byLower = programFileNamesCache.get(program);
  if (!byLower) {
    byLower = new Map();
    for (const fileName of program.getSourceFileNames?.() ?? []) {
      byLower.set(fileName.toLowerCase(), fileName);
    }
    programFileNamesCache.set(program, byLower);
  }
  return byLower.get(canonicalPath.toLowerCase());
}

function clampPosition(position, length) {
  if (!Number.isFinite(position) || position < 0) return 0;
  if (position > length) return length;
  return position;
}

function nodeStart(sf, node) {
  const pos = clampPosition(node.pos, sf.text.length);
  if (typeof ast?.skipTrivia === "function") {
    return clampPosition(ast.skipTrivia(sf.text, pos), sf.text.length);
  }
  return pos;
}

function hasDeclareModifier(node) {
  if (!SyntaxKind || !Array.isArray(node.modifiers)) return false;
  return node.modifiers.some((modifier) => modifier.kind === SyntaxKind.DeclareKeyword);
}

function rangeOverlapsAny(start, end, errorRanges) {
  for (const [eStart, eEnd] of errorRanges) {
    if (eStart === eEnd) {
      if (eStart >= start && eStart <= end) return true;
    } else if (eStart < end && eEnd > start) {
      return true;
    }
  }
  return false;
}

function findCharBackward(text, from, limit, target) {
  let cursor = from - 1;
  while (cursor >= limit) {
    const ch = text[cursor];
    if (ch === target) return cursor;
    if (/\s/.test(ch)) {
      cursor -= 1;
      continue;
    }
    if (ch === "/" && cursor > limit && text[cursor - 1] === "*") {
      const open = text.lastIndexOf("/*", cursor - 2);
      if (open < limit) return -1;
      cursor = open - 1;
      continue;
    }
    return -1;
  }
  return -1;
}

function findCharForward(text, from, limit, target) {
  let cursor = from;
  while (cursor < limit) {
    const ch = text[cursor];
    if (ch === target) return cursor;
    if (/\s/.test(ch)) {
      cursor += 1;
      continue;
    }
    if (ch === "/" && cursor + 1 < limit && text[cursor + 1] === "*") {
      const close = text.indexOf("*/", cursor + 2);
      if (close < 0 || close + 2 > limit) return -1;
      cursor = close + 2;
      continue;
    }
    return -1;
  }
  return -1;
}

function findTypeOnlyRegions(sf, bytesAt, rawErrorRanges) {
  if (!SyntaxKind || !rawErrorRanges.length) return [];
  const text = sf.text;
  const textLen = text.length;
  const data = { bytesAt };
  const errorRanges = rawErrorRanges
    .filter((pair) => Array.isArray(pair) && pair.length === 2)
    .map(([startByte, endByte]) => {
      const start = byteToPosition(data, startByte);
      const end = byteToPosition(data, endByte);
      return start <= end ? [start, end] : [end, start];
    });
  if (!errorRanges.length) return [];

  const matched = [];
  const pushIfOverlaps = (start, end, kindName) => {
    const s = clampPosition(start, textLen);
    const e = clampPosition(end, textLen);
    if (s >= e) return false;
    if (!rangeOverlapsAny(s, e, errorRanges)) return false;
    matched.push({ start: s, end: e, kind: kindName });
    return true;
  };

  const isWholeTypeOnly = (node) => {
    if (
      node.kind === SyntaxKind.TypeAliasDeclaration ||
      node.kind === SyntaxKind.InterfaceDeclaration
    ) {
      return true;
    }
    if (node.kind === SyntaxKind.ExportDeclaration && node.isTypeOnly) {
      return true;
    }
    if (node.kind === SyntaxKind.ImportDeclaration && node.importClause?.isTypeOnly) {
      return true;
    }
    if (node.kind === SyntaxKind.ImportEqualsDeclaration && node.isTypeOnly) {
      return true;
    }
    if (hasDeclareModifier(node)) {
      return true;
    }
    if (node.kind === SyntaxKind.ModuleDeclaration && sf.isDeclarationFile) {
      return true;
    }
    return false;
  };

  const visit = (node) => {
    if (!node) return;
    const start = nodeStart(sf, node);
    const end = clampPosition(node.end, textLen);
    if (!rangeOverlapsAny(start, end, errorRanges)) return;

    const kindName = SyntaxKind[node.kind] ?? String(node.kind);
    if (isWholeTypeOnly(node)) {
      pushIfOverlaps(start, end, kindName);
      return;
    }

    if (
      (node.kind === SyntaxKind.AsExpression || node.kind === SyntaxKind.SatisfiesExpression) &&
      node.type &&
      node.expression
    ) {
      const typeStart = nodeStart(sf, node.type);
      const typeEnd = clampPosition(node.type.end, textLen);
      if (rangeOverlapsAny(node.expression.end, typeEnd, errorRanges)) {
        pushIfOverlaps(node.expression.end, typeEnd, kindName);
      } else if (rangeOverlapsAny(typeStart, typeEnd, errorRanges)) {
        pushIfOverlaps(node.expression.end, typeEnd, kindName);
      }
      visit(node.expression);
      return;
    }

    if (node.type) {
      const typeStart = nodeStart(sf, node.type);
      const typeEnd = clampPosition(node.type.end, textLen);
      if (rangeOverlapsAny(typeStart, typeEnd, errorRanges)) {
        const colon = findCharBackward(text, typeStart, start, ":");
        if (colon >= 0) {
          pushIfOverlaps(colon, typeEnd, `${kindName}.type`);
        }
      }
    }

    if (Array.isArray(node.typeArguments) && node.typeArguments.length > 0) {
      const firstArg = node.typeArguments[0];
      const lastArg = node.typeArguments[node.typeArguments.length - 1];
      const open = findCharBackward(text, nodeStart(sf, firstArg), start, "<");
      const close = findCharForward(text, clampPosition(lastArg.end, textLen), end, ">");
      if (open >= 0 && close >= 0 && rangeOverlapsAny(open, close + 1, errorRanges)) {
        pushIfOverlaps(open, close + 1, `${kindName}.typeArguments`);
      }
    }

    if (Array.isArray(node.typeParameters) && node.typeParameters.length > 0) {
      const firstParam = node.typeParameters[0];
      const lastParam = node.typeParameters[node.typeParameters.length - 1];
      const open = findCharBackward(text, nodeStart(sf, firstParam), start, "<");
      const close = findCharForward(text, clampPosition(lastParam.end, textLen), end, ">");
      if (open >= 0 && close >= 0 && rangeOverlapsAny(open, close + 1, errorRanges)) {
        pushIfOverlaps(open, close + 1, `${kindName}.typeParameters`);
      }
    }

    if (typeof node.forEachChild === "function") {
      node.forEachChild((child) => {
        if (child !== node.type) visit(child);
      });
    }
  };

  visit(sf);
  matched.sort((a, b) => a.start - b.start || b.end - a.end);
  const merged = [];
  for (const item of matched) {
    const previous = merged[merged.length - 1];
    if (previous && item.start <= previous.end) {
      if (item.end > previous.end) {
        previous.end = item.end;
      }
      continue;
    }
    merged.push({ start: item.start, end: item.end, kind: item.kind });
  }
  return merged.map((item) => ({
    start: bytesAt[item.start],
    end: bytesAt[item.end],
    kind: item.kind,
  }));
}

function matchesCompilerPaths(compilerOptions, specifier) {
  const paths = compilerOptions?.paths;
  if (!paths || typeof paths !== "object") return false;
  for (const pattern of Object.keys(paths)) {
    const star = pattern.indexOf("*");
    if (star >= 0) {
      const prefix = pattern.slice(0, star);
      const suffix = pattern.slice(star + 1);
      if (
        specifier.length >= prefix.length + suffix.length &&
        specifier.startsWith(prefix) &&
        specifier.endsWith(suffix)
      ) {
        return true;
      }
    } else if (pattern === specifier) {
      return true;
    }
  }
  return false;
}

function resolutionPriority(status) {
  if (status === "file") return 3;
  if (status === "ambient") return 2;
  return 1;
}

function defaultExportResolution(fileProject, sf) {
  const checker = fileProject?.checker;
  if (
    !checker ||
    typeof checker.getSymbolAtLocation !== "function" ||
    typeof checker.getExportsOfModule !== "function" ||
    typeof checker.getAliasedSymbol !== "function" ||
    typeof checker.isUnknownSymbol !== "function"
  ) {
    return undefined;
  }
  try {
    const moduleSymbol = checker.getSymbolAtLocation(sf);
    if (!moduleSymbol) return undefined;
    const exported = checker
      .getExportsOfModule(moduleSymbol)
      .find((symbol) => symbol.name === "default");
    if (!exported) return { status: "missing" };
    let target = exported;
    if (SymbolFlags && exported.flags & SymbolFlags.Alias) {
      target = checker.getAliasedSymbol(exported);
    }
    if (checker.isUnknownSymbol(target)) {
      return {
        status: "unresolved",
        reason: "the default export alias could not be resolved by the compiler",
      };
    }
    const handle = target.valueDeclaration ?? target.declarations?.[0];
    if (!handle || typeof handle.path !== "string") {
      return { status: "unresolved", reason: "the default export has no value declaration" };
    }
    const node = typeof handle.resolve === "function" ? handle.resolve(fileProject) : undefined;
    const declaredName = typeof node?.name?.text === "string" ? node.name.text : undefined;
    const name = target.name === "default" ? (declaredName ?? "default") : target.name;
    const resolvedSf = fileProject.program.getSourceFile(handle.path);
    const path =
      resolvedSf?.fileName ?? lookupProgramFileName(fileProject.program, handle.path) ?? handle.path;
    return {
      status: "resolved",
      path,
      name,
      kind: ast?.SyntaxKind?.[handle.kind] ?? String(handle.kind),
    };
  } catch (error) {
    return {
      status: "unresolved",
      reason: `compiler default-export resolution failed: ${String(error)}`,
    };
  }
}


// Standard platform reads that become session or request facts. A node qualifies only when
// the checker resolves it to the default-library declaration named here: the owning
// interface (or global) and the member. The member name narrows which nodes are asked, so
// checker queries stay proportional to candidate reads instead of every call in the project.
const PLATFORM_READS = {
  storage: { owner: "Storage", members: ["getItem"] },
  cookieStore: { owner: "CookieStore", members: ["get", "getAll"] },
  documentCookie: { owner: "Document", members: ["cookie"] },
  fetch: { members: ["fetch"] },
};
const PLATFORM_WRITES = {
  storage: { owner: "Storage", members: ["setItem"] },
};
// Platform JSON serializer entry points; membership is proven against the default library
// exactly like storage reads, so a userland `JSON` shadow never produces a proof.
const JSON_PARSE = { owner: "JSON", members: ["parse"] };
const JSON_STRINGIFY = { owner: "JSON", members: ["stringify"] };
// Default-library globals whose value is a `Storage`; the checker symbol name selects which.
const STORAGE_GLOBALS = { localStorage: "localStorage", sessionStorage: "sessionStorage" };
const COOKIE_STORE_GLOBALS = ["cookieStore"];
const defaultLibraryCache = new Map();

function declarationIsDefaultLibrary(program, declaration) {
  const path = declaration?.path ?? declaration?.fileName;
  if (typeof path !== "string") return false;
  if (defaultLibraryCache.has(path)) return defaultLibraryCache.get(path);
  let isDefault = false;
  try {
    const metadata =
      typeof program?.getSourceFileMetadata === "function"
        ? program.getSourceFileMetadata(path)
        : undefined;
    if (typeof metadata?.isDefaultLibrary === "boolean") {
      isDefault = metadata.isDefaultLibrary;
    } else if (typeof program?.isSourceFileDefaultLibrary === "function") {
      const sourceFile = program.getSourceFile(path);
      isDefault = Boolean(sourceFile && program.isSourceFileDefaultLibrary(sourceFile));
    }
  } catch {
    isDefault = false;
  }
  defaultLibraryCache.set(path, isDefault);
  return isDefault;
}

function symbolIsDefaultLibrary(program, symbol) {
  if (!symbol) return false;
  const declarations = symbol.declarations?.length ? symbol.declarations : [symbol.valueDeclaration];
  return declarations.some((declaration) => declarationIsDefaultLibrary(program, declaration));
}

function symbolParentName(symbol) {
  try {
    return typeof symbol?.getParent === "function" ? symbol.getParent()?.name : undefined;
  } catch {
    return undefined;
  }
}

/// True when the checker symbol is `owner.member` declared in the default library.
function isDefaultLibraryMember(program, symbol, read) {
  return Boolean(
    symbol &&
      read.members.includes(symbol.name) &&
      symbolIsDefaultLibrary(program, symbol) &&
      (read.owner === undefined || symbolParentName(symbol) === read.owner),
  );
}

function symbolAt(checker, node) {
  if (!node) return undefined;
  try {
    const target = node.kind === SyntaxKind.PropertyAccessExpression ? node.name : node;
    return checker.getSymbolAtLocation(target) ?? undefined;
  } catch {
    return undefined;
  }
}

function declarationNode(declaration) {
  try {
    return typeof declaration?.resolve === "function" ? declaration.resolve() : declaration;
  } catch {
    return undefined;
  }
}

/// Follow an expression to the default-library global it denotes: the global itself,
/// `window.x` / `globalThis.x`, or a `const` binding initialized with one of those.
function defaultLibraryGlobal(program, checker, expression, depth = 0) {
  if (!expression || depth > 4) return undefined;
  let node = expression;
  while (
    node &&
    (node.kind === SyntaxKind.ParenthesizedExpression ||
      node.kind === SyntaxKind.NonNullExpression ||
      node.kind === SyntaxKind.AsExpression ||
      node.kind === SyntaxKind.SatisfiesExpression)
  ) {
    node = node.expression;
  }
  if (node?.kind !== SyntaxKind.Identifier && node?.kind !== SyntaxKind.PropertyAccessExpression) {
    return undefined;
  }
  const symbol = symbolAt(checker, node);
  if (!symbol) return undefined;
  if (symbolIsDefaultLibrary(program, symbol)) return symbol.name;
  if (node.kind !== SyntaxKind.Identifier) return undefined;
  const declaration = declarationNode(symbol.valueDeclaration);
  const list = declaration?.parent;
  const constList =
    list?.kind === SyntaxKind.VariableDeclarationList &&
    ast?.NodeFlags?.Const !== undefined &&
    (list.flags & ast.NodeFlags.Const) !== 0;
  if (
    declaration?.kind !== SyntaxKind.VariableDeclaration ||
    !constList ||
    declaration.name?.kind !== SyntaxKind.Identifier ||
    !declaration.initializer
  ) {
    return undefined;
  }
  return defaultLibraryGlobal(program, checker, declaration.initializer, depth + 1);
}

function byteRange(data, start, end) {
  return {
    start: data.bytesAt[clampPosition(start, data.text.length)],
    end: data.bytesAt[clampPosition(end, data.text.length)],
  };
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

function shapeFromTypeNode(checker, node) {
  const type = bodyTypeFromTypeNode(checker, node);
  return type ? meaningfulConsumerShape(checker, type, node) : undefined;
}

function shapeFromType(checker, type, at) {
  return type ? meaningfulConsumerShape(checker, type, at) : undefined;
}

function shapeProofEvidence(shape, kind, node) {
  if (!shape || shape.kind === "unknown") return undefined;
  return { shape, proof: { kind, node } };
}

function explicitConsumerEvidence(checker, readCall) {
  const parent = readCall.parent;
  const comparisonOperators = [
    SyntaxKind.EqualsEqualsToken,
    SyntaxKind.EqualsEqualsEqualsToken,
    SyntaxKind.ExclamationEqualsToken,
    SyntaxKind.ExclamationEqualsEqualsToken,
  ];
  if (parent?.kind === SyntaxKind.BinaryExpression && comparisonOperators.includes(parent.operatorToken?.kind)) {
    const other = parent.left === readCall ? parent.right : parent.left;
    const literalType = other && checker.getTypeAtLocation(other);
    if (literalType?.flags & (TypeFlags.StringLiteral | TypeFlags.NumberLiteral | TypeFlags.BooleanLiteral)) {
      return shapeProofEvidence(describeType(checker, literalType, 0, other, new Set()), "literalComparison", parent);
    }
  }
  let node = readCall.parent;
  let depth = 0;
  while (node && depth < 8) {
    if (
      node.kind === SyntaxKind.AsExpression ||
      node.kind === SyntaxKind.TypeAssertionExpression ||
      node.kind === SyntaxKind.SatisfiesExpression
    ) {
      return shapeProofEvidence(
        shapeFromTypeNode(checker, node.type) ?? shapeFromType(checker, checker.getTypeAtLocation(node), node),
        "assertion",
        node,
      );
    }
    if (node.kind === SyntaxKind.VariableDeclaration && node.type) {
      return shapeProofEvidence(shapeFromTypeNode(checker, node.type), "annotatedBinding", node);
    }
    if (node.kind === SyntaxKind.ReturnStatement) {
      let fn = node.parent;
      while (fn && ![SyntaxKind.FunctionDeclaration, SyntaxKind.ArrowFunction, SyntaxKind.FunctionExpression, SyntaxKind.MethodDeclaration].includes(fn.kind)) fn = fn.parent;
      if (fn?.type) return shapeProofEvidence(shapeFromTypeNode(checker, fn.type), "returnType", fn);
    }
    node = node.parent;
    depth += 1;
  }
  return undefined;
}

function isTransparentWrapper(node) {
  return (
    node &&
    (node.kind === SyntaxKind.ParenthesizedExpression ||
      node.kind === SyntaxKind.NonNullExpression ||
      node.kind === SyntaxKind.AsExpression ||
      node.kind === SyntaxKind.SatisfiesExpression)
  );
}

function unwrapTransparentExpression(node) {
  let current = node;
  let depth = 0;
  while (isTransparentWrapper(current) && depth < 8) {
    current = current.expression;
    depth += 1;
  }
  return current;
}

function transparentParent(child, parent) {
  if (!parent) return false;
  if (isTransparentWrapper(parent) && parent.expression === child) return true;
  // The left operand of `??` or `||` flows its value into the composite expression.
  return Boolean(
    parent.kind === SyntaxKind.BinaryExpression &&
      parent.left === child &&
      (parent.operatorToken?.kind === SyntaxKind.QuestionQuestionToken ||
        parent.operatorToken?.kind === SyntaxKind.BarBarToken),
  );
}

function climbTransparentExpression(node) {
  let current = node;
  let depth = 0;
  while (current && transparentParent(current, current.parent) && depth < 8) {
    current = current.parent;
    depth += 1;
  }
  return current;
}


// ECMAScript applies a `JSON.parse` reviver only when it is callable and a
// `JSON.stringify` replacer only when it is callable or an array. A checker-proven
// `null`/`undefined` second argument is inert, so the first argument's type is the
// exact parsed or serialized shape; anything else is not a shape proof.
function isInertJsonSecondArgument(checker, argument) {
  if (!argument) return true;
  const type = checker.getTypeAtLocation(argument);
  return Boolean(type && type.flags & (TypeFlags.Null | TypeFlags.Undefined));
}

function isDefaultJsonCall(program, checker, node, member) {
  return Boolean(
    node?.kind === SyntaxKind.CallExpression &&
      isDefaultLibraryMember(program, symbolAt(checker, node.expression), member),
  );
}

// The read's value reaches a platform `JSON.parse` only through value-preserving expressions.
function jsonParseConsumer(program, checker, readCall) {
  const climbed = climbTransparentExpression(readCall);
  const parent = climbed?.parent;
  if (
    parent?.kind === SyntaxKind.CallExpression &&
    parent.arguments?.[0] === climbed &&
    isInertJsonSecondArgument(checker, parent.arguments?.[1]) &&
    isDefaultJsonCall(program, checker, parent, JSON_PARSE)
  ) {
    return parent;
  }
  return undefined;
}

function isConstIdentifierDeclaration(declaration) {
  const list = declaration?.parent;
  return Boolean(
    declaration?.kind === SyntaxKind.VariableDeclaration &&
      declaration.name?.kind === SyntaxKind.Identifier &&
      declaration.initializer &&
      list?.kind === SyntaxKind.VariableDeclarationList &&
      ast?.NodeFlags?.Const !== undefined &&
      (list.flags & ast.NodeFlags.Const) !== 0,
  );
}

// A user-defined type-guard signature: the checker resolves a type predicate whose
// declaration is project code, never the default library or an installed package.
function typePredicateForGuardCall(program, checker, call) {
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
    rawDeclaration?.path ??
    rawDeclaration?.fileName ??
    resolved?.path ??
    resolved?.fileName;
  if (typeof path !== "string" || isNodeModulesPath(path)) return undefined;
  if (declarationIsDefaultLibrary(program, rawDeclaration)) return undefined;
  return predicate;
}

// Prove that the parsed value flows into a user-defined type guard, either directly
// (`isUser(JSON.parse(...))`) or through exact `const` copies. Conflicting or absent
// proofs produce no evidence; the consumer then stays opaque.
function typeGuardEvidenceForParse(program, checker, parseCall, calls, declarations) {
  const aliases = new Set();
  const outer = climbTransparentExpression(parseCall);
  if (
    outer?.parent?.kind === SyntaxKind.VariableDeclaration &&
    outer.parent.initializer === outer &&
    isConstIdentifierDeclaration(outer.parent)
  ) {
    const symbol = symbolAt(checker, outer.parent.name);
    if (symbol) aliases.add(symbol);
  }
  for (let round = 0; round < 4; round += 1) {
    let grew = false;
    for (const declaration of declarations) {
      if (!isConstIdentifierDeclaration(declaration)) continue;
      const symbol = symbolAt(checker, declaration.name);
      if (!symbol || aliases.has(symbol)) continue;
      const init = unwrapTransparentExpression(declaration.initializer);
      if (init?.kind === SyntaxKind.Identifier && aliases.has(symbolAt(checker, init))) {
        aliases.add(symbol);
        grew = true;
      }
    }
    if (!grew) break;
  }
  const matches = [];
  for (const call of calls) {
    if (call === parseCall) continue;
    const indexes = [];
    (call.arguments ?? []).forEach((argument, index) => {
      const unwrapped = unwrapTransparentExpression(argument);
      if (unwrapped === parseCall) {
        indexes.push(index);
        return;
      }
      if (unwrapped?.kind === SyntaxKind.Identifier && aliases.has(symbolAt(checker, unwrapped))) {
        indexes.push(index);
      }
    });
    if (!indexes.length) continue;
    const predicate = typePredicateForGuardCall(program, checker, call);
    if (!predicate || !indexes.includes(predicate.parameterIndex)) continue;
    matches.push({ call, predicate });
  }
  if (!matches.length) return undefined;
  const proven = new Map();
  for (const match of matches) {
    const shape = describeType(checker, match.predicate.type, 0, match.call, new Set());
    if (!shape || shape.kind === "unknown") continue;
    if (!proven.has(JSON.stringify(shape))) proven.set(JSON.stringify(shape), { shape, match });
  }
  if (proven.size !== 1) return undefined;
  const first = proven.values().next().value;
  return { shape: first.shape, proof: { kind: "typeGuard", node: first.match.call } };
}

function consumerEvidenceForRead(program, checker, readCall, calls, declarations) {
  const explicit = explicitConsumerEvidence(checker, readCall);
  if (explicit) return explicit;
  const parseCall = jsonParseConsumer(program, checker, readCall);
  if (parseCall) {
    const guard = typeGuardEvidenceForParse(program, checker, parseCall, calls, declarations);
    if (guard) return guard;
  }
  return { shape: { kind: "string" } };
}

function propertyAccessNamed(node, name) {
  return node?.kind === SyntaxKind.PropertyAccessExpression && node.name?.text === name;
}

function jsonCallEvidence(checker, root) {
  let consumesJson = false;
  let shape;
  const visit = (node) => {
    if (!node || shape?.kind === "object") return;
    if (node.kind === SyntaxKind.CallExpression && propertyAccessNamed(node.expression, "json")) {
      consumesJson = true;
      const generic = Array.isArray(node.typeArguments) && node.typeArguments.length === 1
        ? shapeFromTypeNode(checker, node.typeArguments[0])
        : undefined;
      if (generic && generic.kind !== "unknown") shape = generic;
      const parent = node.parent;
      if (
        parent?.kind === SyntaxKind.AsExpression ||
        parent?.kind === SyntaxKind.TypeAssertionExpression ||
        parent?.kind === SyntaxKind.SatisfiesExpression
      ) {
        const asserted = shapeFromTypeNode(checker, parent.type);
        if (asserted && asserted.kind !== "unknown") shape = asserted;
      }
    }
    if (typeof node.forEachChild === "function") node.forEachChild(visit);
  };
  visit(root);
  return { consumesJson, shape };
}

function responseShapeForFetch(checker, fetchCall) {
  let consumesJson = false;
  let chainedShape;
  let node = fetchCall.parent;
  let depth = 0;
  while (node && depth < 12) {
    if (node.kind === SyntaxKind.CallExpression && propertyAccessNamed(node.expression, "json")) {
      consumesJson = true;
      const generic = Array.isArray(node.typeArguments) && node.typeArguments.length === 1
        ? shapeFromTypeNode(checker, node.typeArguments[0])
        : undefined;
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
    if (
      node.kind === SyntaxKind.AsExpression ||
      node.kind === SyntaxKind.TypeAssertionExpression ||
      node.kind === SyntaxKind.SatisfiesExpression
    ) {
      return shapeFromTypeNode(checker, node.type) ?? chainedShape;
    }
    if (node.kind === SyntaxKind.VariableDeclaration && node.type) {
      return shapeFromTypeNode(checker, node.type) ?? chainedShape;
    }
    if (node.kind === SyntaxKind.ReturnStatement) {
      let fn = node.parent;
      while (fn && ![SyntaxKind.FunctionDeclaration, SyntaxKind.ArrowFunction, SyntaxKind.FunctionExpression, SyntaxKind.MethodDeclaration].includes(fn.kind)) fn = fn.parent;
      if (fn?.type) return shapeFromTypeNode(checker, fn.type) ?? chainedShape;
    }
    node = node.parent;
    depth += 1;
  }
  return chainedShape;
}

function literalMethodForFetch(checker, node) {
  const init = node.arguments?.[1];
  if (init?.kind !== SyntaxKind.ObjectLiteralExpression) return undefined;
  for (const property of init.properties ?? []) {
    if (property?.kind !== SyntaxKind.PropertyAssignment || property.name?.text !== "method") continue;
    const type = checker.getTypeAtLocation(property.initializer);
    if (type?.flags & TypeFlags.StringLiteral) return String(type.value);
  }
  return undefined;
}

function browserFactsForFile(sf, relativeFile, program, checker) {
  if (!SyntaxKind || typeof checker?.getSymbolAtLocation !== "function") {
    return { sessionReads: [], sessionWrites: [], fetchReads: [] };
  }
  const sessionReads = [];
  const sessionWrites = [];
  const fetchReads = [];
  // Value-flow proofs need the whole file because a guard call or alias binding can
  // appear after the read it narrows. Collection is syntactic; checker queries still
  // happen only for candidate reads, writes, and guard calls.
  const variableDeclarations = [];
  const callExpressions = [];
  const collect = (node) => {
    if (node.kind === SyntaxKind.VariableDeclaration) variableDeclarations.push(node);
    if (node.kind === SyntaxKind.CallExpression) callExpressions.push(node);
    if (typeof node.forEachChild === "function") node.forEachChild(collect);
  };
  collect(sf);
  // Byte offsets are only computed for files that actually contain a fact; caching a byte map
  // for every inspected file would hold memory for the whole project.
  let data;
  const locationFor = (node) => {
    data ??= { text: sf.text, bytesAt: conversionForText(sf.text) };
    const range = byteRange(data, nodeStart(sf, node), node.end);
    const lc = sf.getLineAndCharacterOfPosition(nodeStart(sf, node));
    return {
      file: relativeFile,
      line: lc.line + 1,
      column: lc.character + 1,
      start: range.start,
      end: range.end,
    };
  };
  const pushSessionRead = (node, mechanism, key, unresolved, evidence) => {
    const location = locationFor(node);
    sessionReads.push({
      id: `${relativeFile}#session-read.${location.start}`,
      mechanism,
      key: key ?? undefined,
      consumerType: { kind: "unknown" },
      consumerShape: evidence.shape,
      consumerShapeProof: evidence.proof
        ? { kind: evidence.proof.kind, location: locationFor(evidence.proof.node) }
        : undefined,
      origin: "compiler",
      location,
      unresolved,
    });
  };
  const pushSessionWrite = (node, mechanism, key, valueShape) => {
    const location = locationFor(node);
    sessionWrites.push({
      id: `${relativeFile}#session-write.${location.start}`,
      mechanism,
      key,
      valueShape,
      origin: "compiler",
      location,
    });
  };
  const pushFetchRead = (node, url, method, responseShape, unresolved) => {
    const location = locationFor(node);
    fetchReads.push({
      id: `${relativeFile}#fetch-read.${location.start}`,
      url: url ?? undefined,
      method: method ?? undefined,
      responseShape,
      origin: "compiler",
      location,
      unresolved,
    });
  };
  const literalKey = (argument) => {
    const type = argument && checker.getTypeAtLocation(argument);
    return type?.flags & TypeFlags.StringLiteral ? String(type.value) : undefined;
  };
  const calleeName = (callee) =>
    callee?.kind === SyntaxKind.Identifier
      ? callee.text
      : callee?.kind === SyntaxKind.PropertyAccessExpression
        ? callee.name?.text
        : undefined;
  const visit = (node) => {
    if (node.kind === SyntaxKind.CallExpression && node.arguments?.length >= 1) {
      const callee = node.expression;
      const name = calleeName(callee);
      if (
        callee?.kind === SyntaxKind.PropertyAccessExpression &&
        (PLATFORM_READS.storage.members.includes(name) || PLATFORM_READS.cookieStore.members.includes(name))
      ) {
        const method = symbolAt(checker, callee);
        let mechanism;
        if (isDefaultLibraryMember(program, method, PLATFORM_READS.storage)) {
          mechanism = STORAGE_GLOBALS[defaultLibraryGlobal(program, checker, callee.expression)];
        } else if (isDefaultLibraryMember(program, method, PLATFORM_READS.cookieStore)) {
          const global = defaultLibraryGlobal(program, checker, callee.expression);
          if (COOKIE_STORE_GLOBALS.includes(global)) mechanism = "cookieStore";
        }
        if (mechanism) {
          const key = literalKey(node.arguments[0]);
          pushSessionRead(
            node,
            mechanism,
            key,
            key === undefined ? "storage or cookie key is dynamic or not a checker string literal" : undefined,
            consumerEvidenceForRead(program, checker, node, callExpressions, variableDeclarations),
          );
        }
      }
      if (
        callee?.kind === SyntaxKind.PropertyAccessExpression &&
        PLATFORM_WRITES.storage.members.includes(name) &&
        node.arguments?.length >= 2
      ) {
        const method = symbolAt(checker, callee);
        const mechanism = isDefaultLibraryMember(program, method, PLATFORM_WRITES.storage)
          ? STORAGE_GLOBALS[defaultLibraryGlobal(program, checker, callee.expression)]
          : undefined;
        if (mechanism) {
          const key = literalKey(node.arguments[0]);
          const serialized = unwrapTransparentExpression(node.arguments[1]);
          if (
            key !== undefined &&
            isDefaultJsonCall(program, checker, serialized, JSON_STRINGIFY) &&
            (serialized.arguments ?? []).length >= 1 &&
            isInertJsonSecondArgument(checker, serialized.arguments?.[1])
          ) {
            const valueArgument = unwrapTransparentExpression(serialized.arguments[0]);
            const valueShape = shapeFromType(checker, checker.getTypeAtLocation(valueArgument), valueArgument);
            // Only a representable serialized type is a proof; `any`, `unknown` and
            // unserializable types record nothing rather than guessing a seed.
            if (valueShape && valueShape.kind !== "unknown") {
              pushSessionWrite(node, mechanism, key, valueShape);
            }
          }
        }
      }
      if (
        PLATFORM_READS.fetch.members.includes(name) &&
        isDefaultLibraryMember(program, symbolAt(checker, callee), PLATFORM_READS.fetch)
      ) {
        const url = literalKey(node.arguments[0]);
        const method = literalMethodForFetch(checker, node);
        const responseShape = responseShapeForFetch(checker, node);
        const unresolvedParts = [];
        if (url === undefined) unresolvedParts.push("fetch URL is dynamic or not a checker string literal");
        if (!responseShape || responseShape.kind === "unknown") {
          unresolvedParts.push("fetch JSON body consumer type is not proven");
        }
        pushFetchRead(
          node,
          url,
          method,
          responseShape?.kind === "unknown" ? undefined : responseShape,
          unresolvedParts.length ? unresolvedParts.join("; ") : undefined,
        );
      }
    }
    if (
      node.kind === SyntaxKind.PropertyAccessExpression &&
      PLATFORM_READS.documentCookie.members.includes(node.name?.text)
    ) {
      const isWrite = node.parent?.kind === SyntaxKind.BinaryExpression && node.parent.left === node;
      if (!isWrite && isDefaultLibraryMember(program, symbolAt(checker, node), PLATFORM_READS.documentCookie)) {
        pushSessionRead(
          node,
          "documentCookie",
          undefined,
          "document.cookie exposes an aggregate string; no key is statically proven",
          { shape: { kind: "string" } },
        );
      }
    }
    if (typeof node.forEachChild === "function") node.forEachChild(visit);
  };
  visit(sf);
  return { sessionReads, sessionWrites, fetchReads };
}

function isNodeModulesPath(filePath) {
  return (
    typeof filePath === "string" &&
    (filePath.includes("/node_modules/") || filePath.includes("\\node_modules\\"))
  );
}

function packageNameFromExternalPath(filePath) {
  if (typeof filePath !== "string") return null;
  const normalized = filePath.replaceAll("\\", "/");
  const marker = "/node_modules/";
  const at = normalized.lastIndexOf(marker);
  if (at < 0) return null;
  const rest = normalized.slice(at + marker.length);
  const parts = rest.split("/").filter(Boolean);
  if (!parts.length) return null;
  if (parts[0].startsWith("@")) {
    return parts.length >= 2 ? `${parts[0]}/${parts[1]}` : null;
  }
  return parts[0];
}

function enclosingAmbientModule(node) {
  let current = node?.parent;
  while (current) {
    if (
      current.kind === SyntaxKind.ModuleDeclaration &&
      current.name?.kind === SyntaxKind.StringLiteral &&
      typeof current.name.text === "string" &&
      current.name.text
    ) {
      return current.name.text;
    }
    current = current.parent;
  }
  return null;
}

function unwrapJsxExpression(expr) {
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

function collectNonIntrinsicJsxTags(sf) {
  if (!SyntaxKind || !/\.[cm]?[jt]sx$/i.test(sf.fileName ?? "")) return [];
  const tags = [];
  const visit = (node) => {
    if (!node) return;
    if (
      node.kind === SyntaxKind.JsxOpeningElement ||
      node.kind === SyntaxKind.JsxSelfClosingElement
    ) {
      const tagName = node.tagName;
      if (tagName) {
        if (tagName.kind === SyntaxKind.Identifier) {
          if (typeof tagName.text === "string" && tagName.text && !/^[a-z]/.test(tagName.text)) {
            tags.push(tagName);
          }
        } else if (tagName.kind === SyntaxKind.PropertyAccessExpression) {
          tags.push(tagName);
        }
      }
    }
    if (typeof node.forEachChild === "function") {
      node.forEachChild(visit);
    }
  };
  visit(sf);
  return tags;
}

function resolveFileJsxSymbols(fileProject, sf, bytesAt, symbolCache, specCache) {
  const checker = fileProject.checker;
  const program = fileProject.program;
  if (!SyntaxKind || typeof checker?.getSymbolAtLocation !== "function") return {};
  const tagNodes = collectNonIntrinsicJsxTags(sf);
  if (!tagNodes.length) return {};

  const isExternalModuleSpec = (specNode) => {
    const spec = specNode?.text;
    if (typeof spec !== "string" || !spec) return false;
    const ownerPath = specNode.getSourceFile?.()?.fileName ?? "";
    const cacheKey = `${ownerPath}\0${spec}`;
    if (specCache.has(cacheKey)) return specCache.get(cacheKey);
    let external = false;
    try {
      const modSym = checker.getSymbolAtLocation(specNode);
      const targetDecl = modSym?.valueDeclaration ?? modSym?.declarations?.[0];
      if (targetDecl && targetDecl.kind === SyntaxKind.SourceFile) {
        const targetSf = program.getSourceFile?.(targetDecl.path);
        external = targetSf
          ? Boolean(program.isSourceFileFromExternalLibrary?.(targetSf))
          : isNodeModulesPath(targetDecl.path);
      } else if (targetDecl && targetDecl.kind === SyntaxKind.ModuleDeclaration) {
        external = true;
      } else {
        external =
          !spec.startsWith(".") &&
          !spec.startsWith("/") &&
          !matchesCompilerPaths(fileProject.compilerOptions, spec);
      }
    } catch {
      external =
        !spec.startsWith(".") &&
        !spec.startsWith("/") &&
        !matchesCompilerPaths(fileProject.compilerOptions, spec);
    }
    specCache.set(cacheKey, external);
    return external;
  };

  const resolveExpr = (expr, depth) => {
    if (!expr || depth > 16) return null;
    const unwrapped = unwrapJsxExpression(expr);
    if (!unwrapped) return null;
    if (unwrapped.kind === SyntaxKind.PropertyAccessExpression) {
      const member = unwrapped.name?.text;
      if (typeof member === "string" && member) {
        const base = resolveExpr(unwrapped.expression, depth + 1);
        if (base) {
          return {
            module: base.module,
            symbol: base.symbol === "*" ? member : `${base.symbol}.${member}`,
          };
        }
      }
      const sym = checker.getSymbolAtLocation(unwrapped);
      return sym ? resolveSymbol(sym, depth + 1) : null;
    }
    if (unwrapped.kind === SyntaxKind.Identifier) {
      const sym = checker.getSymbolAtLocation(unwrapped);
      return sym ? resolveSymbol(sym, depth + 1) : null;
    }
    return null;
  };

  const nextAlias = (sym) => {
    if (typeof checker.getImmediateAliasedSymbol !== "function") return null;
    try {
      const aliased = checker.getImmediateAliasedSymbol(sym);
      if (!aliased || checker.isUnknownSymbol?.(aliased)) return null;
      return aliased;
    } catch {
      return null;
    }
  };

  const resolveSymbol = (sym, depth) => {
    if (!sym || depth > 16 || checker.isUnknownSymbol?.(sym)) return null;
    if (symbolCache.has(sym.id)) return symbolCache.get(sym.id);
    symbolCache.set(sym.id, null);

    let resolved = null;
    const declHandle = sym.valueDeclaration ?? sym.declarations?.[0];
    const decl = declHandle?.resolve?.();
    if (decl) {
      const declPath = declHandle.path ?? decl.getSourceFile?.()?.fileName ?? "";
      const declSf = declPath ? program.getSourceFile?.(declPath) : undefined;
      const declExternal = declSf
        ? Boolean(program.isSourceFileFromExternalLibrary?.(declSf))
        : isNodeModulesPath(declPath);

      if (decl.kind === SyntaxKind.ImportSpecifier) {
        const importDecl = decl.parent?.parent?.parent;
        const specNode =
          importDecl?.kind === SyntaxKind.ImportDeclaration ? importDecl.moduleSpecifier : null;
        const spec = specNode?.text;
        const exportName = decl.propertyName?.text ?? decl.name?.text;
        if (spec && exportName && isExternalModuleSpec(specNode)) {
          resolved = { module: spec, symbol: exportName };
        } else {
          const next = nextAlias(sym);
          if (next) resolved = resolveSymbol(next, depth + 1);
        }
      } else if (decl.kind === SyntaxKind.ImportClause) {
        const importDecl = decl.parent;
        const specNode =
          importDecl?.kind === SyntaxKind.ImportDeclaration ? importDecl.moduleSpecifier : null;
        const spec = specNode?.text;
        if (spec && isExternalModuleSpec(specNode)) {
          resolved = { module: spec, symbol: "default" };
        } else {
          const next = nextAlias(sym);
          if (next) resolved = resolveSymbol(next, depth + 1);
        }
      } else if (decl.kind === SyntaxKind.NamespaceImport) {
        const importDecl = decl.parent?.parent;
        const specNode =
          importDecl?.kind === SyntaxKind.ImportDeclaration ? importDecl.moduleSpecifier : null;
        const spec = specNode?.text;
        if (spec && isExternalModuleSpec(specNode)) {
          resolved = { module: spec, symbol: "*" };
        }
      } else if (decl.kind === SyntaxKind.ExportSpecifier) {
        const exportDecl = decl.parent?.parent;
        const specNode =
          exportDecl?.kind === SyntaxKind.ExportDeclaration ? exportDecl.moduleSpecifier : null;
        const spec = specNode?.text;
        const exportName = decl.propertyName?.text ?? decl.name?.text;
        if (spec && exportName) {
          if (isExternalModuleSpec(specNode)) {
            resolved = { module: spec, symbol: exportName };
          } else {
            const next = nextAlias(sym);
            if (next) resolved = resolveSymbol(next, depth + 1);
          }
        } else {
          const localTarget =
            (typeof checker.getExportSpecifierLocalTargetSymbol === "function"
              ? checker.getExportSpecifierLocalTargetSymbol(decl)
              : null) ?? nextAlias(sym);
          if (localTarget) resolved = resolveSymbol(localTarget, depth + 1);
        }
      } else if (!declExternal && decl.kind === SyntaxKind.ExportAssignment) {
        if (!decl.isExportEquals && decl.expression) {
          resolved = resolveExpr(decl.expression, depth + 1);
        }
      } else if (!declExternal && decl.kind === SyntaxKind.VariableDeclaration) {
        const isConst =
          decl.parent?.kind === SyntaxKind.VariableDeclarationList &&
          NodeFlags &&
          Boolean(decl.parent.flags & NodeFlags.Const);
        if (isConst && decl.initializer) {
          resolved = resolveExpr(decl.initializer, depth + 1);
        }
      } else {
        const ambient = enclosingAmbientModule(decl);
        if (ambient && typeof sym.name === "string" && sym.name) {
          resolved = { module: ambient, symbol: sym.name };
        } else if (declExternal && typeof sym.name === "string" && sym.name) {
          const pkg = packageNameFromExternalPath(declPath);
          if (pkg) resolved = { module: pkg, symbol: sym.name };
        }
      }
    }

    symbolCache.set(sym.id, resolved);
    return resolved;
  };

  const directSymbols = checker.getSymbolAtLocation(tagNodes);
  const jsxSymbols = {};
  for (let index = 0; index < tagNodes.length; index += 1) {
    const tagNode = tagNodes[index];
    let resolved = null;
    if (tagNode.kind === SyntaxKind.PropertyAccessExpression) {
      const member = tagNode.name?.text;
      if (typeof member === "string" && member) {
        const base = resolveExpr(tagNode.expression, 0);
        if (base) {
          resolved = {
            module: base.module,
            symbol: base.symbol === "*" ? member : `${base.symbol}.${member}`,
          };
        }
      }
      if (!resolved && directSymbols[index]) {
        resolved = resolveSymbol(directSymbols[index], 0);
      }
    } else if (directSymbols[index]) {
      resolved = resolveSymbol(directSymbols[index], 0);
    }
    if (resolved && resolved.module && resolved.symbol && resolved.symbol !== "*") {
      const pos = nodeStart(sf, tagNode);
      jsxSymbols[String(bytesAt[pos])] = resolved;
    }
  }
  return jsxSymbols;
}

function moduleResolutionsForFile(fileProject, sf) {
  const imports = sf.imports ?? [];
  const symbols =
    imports.length > 0 && typeof fileProject.checker?.getSymbolAtLocation === "function"
      ? fileProject.checker.getSymbolAtLocation(imports)
      : [];
  const resolutions = {};
  for (let index = 0; index < imports.length; index += 1) {
    const imp = imports[index];
    const spec = imp?.text;
    if (typeof spec !== "string" || !spec) continue;
    const sym = symbols[index];
    const decl = sym?.valueDeclaration ?? sym?.declarations?.[0];
    let entry;
    if (decl && SyntaxKind && decl.kind === SyntaxKind.SourceFile) {
      const resolvedSf = fileProject.program.getSourceFile(decl.path);
      const resolvedPath =
        resolvedSf?.fileName ?? lookupProgramFileName(fileProject.program, decl.path) ?? decl.path;
      const isDeclaration =
        typeof resolvedSf?.isDeclarationFile === "boolean"
          ? resolvedSf.isDeclarationFile
          : /\.(d\.mts|d\.cts|d\.ts)$/i.test(resolvedPath);
      const isExternalLibrary = resolvedSf
        ? Boolean(fileProject.program.isSourceFileFromExternalLibrary?.(resolvedSf))
        : resolvedPath.includes("/node_modules/") || resolvedPath.includes("\\node_modules\\");
      entry = {
        status: "file",
        path: resolvedPath,
        isDeclaration,
        isExternalLibrary,
      };
    } else if (decl && SyntaxKind && decl.kind === SyntaxKind.ModuleDeclaration) {
      entry = { status: "ambient" };
    } else {
      entry = {
        status: "unresolved",
        matchesPaths: matchesCompilerPaths(fileProject.compilerOptions, spec),
      };
    }
    const existing = resolutions[spec];
    if (!existing || resolutionPriority(entry.status) > resolutionPriority(existing.status)) {
      resolutions[spec] = entry;
    }
  }
  return resolutions;
}

function inspectFiles(request) {
  const open = openProject(
    Array.isArray(request.fileChanges)
      ? request.fileChanges.map((file) => resolve(root, file))
      : [],
    request.invalidateAll === true,
  );
  const items = Array.isArray(request.files) ? request.files : [];
  if (!items.length) return [];

  const resolvedItems = items.map((item) => ({
    rawFile: typeof item?.file === "string" ? item.file : "",
    absFile: typeof item?.file === "string" ? resolve(root, item.file) : "",
    errorRanges: Array.isArray(item?.errorRanges) ? item.errorRanges : [],
  }));

  const toOpen = [];
  for (const item of resolvedItems) {
    if (
      !item.absFile ||
      openedExtraFiles.has(item.absFile) ||
      item.absFile.includes("/node_modules/") ||
      item.absFile.includes("\\node_modules\\")
    ) {
      continue;
    }
    if (!open.program.getSourceFile(item.absFile)) {
      toOpen.push(item.absFile);
    }
  }
  if (toOpen.length > 0) {
    const next = updateCompilerSnapshot({ openFiles: toOpen });
    const nextProject = configuredProject(next, tsconfig);
    if (snapshot && snapshot !== next && typeof snapshot.dispose === "function") {
      snapshot.dispose();
    }
    snapshot = next;
    if (nextProject) project = nextProject;
    for (const file of toOpen) openedExtraFiles.add(file);
  }

  const results = [];
  const jsxSymbolCache = new Map();
  const jsxSpecCache = new Map();
  for (const item of resolvedItems) {
    if (!item.absFile) {
      results.push({
        inProgram: false,
        syntaxOk: false,
        syntaxErrors: [],
        typeOnlyRegions: [],
        resolutions: {},
        jsxSymbols: {},
      });
      continue;
    }
    let fileProject = project?.program?.getSourceFile(item.absFile)
      ? project
      : snapshot?.getDefaultProjectForFile?.(item.absFile);
    const sf = fileProject?.program?.getSourceFile?.(item.absFile);
    if (!fileProject || !sf) {
      results.push({
        inProgram: false,
        syntaxOk: false,
        syntaxErrors: [],
        typeOnlyRegions: [],
        resolutions: {},
        jsxSymbols: {},
      });
      continue;
    }

    const rawSyntax = fileProject.program.getSyntacticDiagnostics?.(item.absFile) ?? [];
    const isJsxFile = /\.[cm]?[jt]sx$/i.test(sf.fileName ?? "");
    const needPositions = rawSyntax.length > 0 || item.errorRanges.length > 0 || isJsxFile;
    const bytesAt = needPositions ? conversionForText(sf.text) : null;
    const syntaxErrors = rawSyntax.map((diag) => {
      const pos = clampPosition(diag.pos, sf.text.length);
      const end = clampPosition(diag.end, sf.text.length);
      const lc = sf.getLineAndCharacterOfPosition(pos);
      return {
        line: lc.line + 1,
        column: lc.character + 1,
        start: bytesAt[pos],
        end: bytesAt[end],
        message: typeof diag.text === "string" ? diag.text : "TypeScript syntax error",
      };
    });
    const syntaxOk = syntaxErrors.length === 0;
    const typeOnlyRegions =
      syntaxOk && item.errorRanges.length > 0
        ? findTypeOnlyRegions(sf, bytesAt, item.errorRanges)
        : [];

    const resolutions = moduleResolutionsForFile(fileProject, sf);

    const defaultExport = defaultExportResolution(fileProject, sf);
    const browserFacts = browserFactsForFile(sf, item.rawFile, fileProject.program, fileProject.checker);
    const jsxSymbols =
      isJsxFile && bytesAt
        ? resolveFileJsxSymbols(fileProject, sf, bytesAt, jsxSymbolCache, jsxSpecCache)
        : {};

    results.push({
      inProgram: true,
      syntaxOk,
      syntaxErrors,
      typeOnlyRegions,
      resolutions,
      defaultExport,
      sessionReads: browserFacts.sessionReads,
      sessionWrites: browserFacts.sessionWrites,
      fetchReads: browserFacts.fetchReads,
      jsxSymbols,
    });
  }
  return results;
}

function projectRelativeFile(filePath) {
  if (typeof filePath !== "string" || !filePath) return undefined;
  const relativePath = relative(root, filePath);
  if (!relativePath || relativePath.startsWith("..") || isAbsolute(relativePath)) return undefined;
  return relativePath.replaceAll("\\", "/");
}

function programTypeScriptSource(open, name) {
  let sf;
  try {
    sf = open.program.getSourceFile(name);
  } catch {
    return undefined;
  }
  const filePath = typeof sf?.fileName === "string" ? sf.fileName : typeof name === "string" ? name : undefined;
  if (!filePath || sf?.isDeclarationFile || !/\.[cm]?tsx?$/i.test(filePath)) return undefined;
  if (isNodeModulesPath(filePath)) return undefined;
  let metadata;
  try {
    metadata =
      typeof open.program.getSourceFileMetadata === "function"
        ? open.program.getSourceFileMetadata(filePath)
        : undefined;
  } catch {
    metadata = undefined;
  }
  if (metadata?.isDefaultLibrary || metadata?.isFromExternalLibrary) return undefined;
  try {
    if (sf && open.program.isSourceFileFromExternalLibrary?.(sf)) return undefined;
  } catch {
    return undefined;
  }
  const relativeFile = projectRelativeFile(filePath);
  if (!relativeFile) return undefined;
  return { sf, filePath, relativeFile };
}

// Inspect the TypeScript source files selected by the project's own tsconfig program.
// Declaration files, default libraries, external packages and non-TypeScript component
// markup are not sources; framework ambient declarations still participate through the
// program's normal type resolution.
function inspectProgramFiles(request) {
  const open = openProject(
    Array.isArray(request.fileChanges)
      ? request.fileChanges.map((file) => resolve(root, file))
      : [],
    request.invalidateAll === true,
  );
  const rows = [];
  const seen = new Set();
  for (const name of open.program.getSourceFileNames?.() ?? []) {
    const item = programTypeScriptSource(open, name);
    if (!item || seen.has(item.relativeFile)) continue;
    seen.add(item.relativeFile);
    const browserFacts = browserFactsForFile(item.sf, item.relativeFile, open.program, open.checker);
    rows.push({
      file: item.relativeFile,
      inProgram: true,
      resolutions: moduleResolutionsForFile(open, item.sf),
      sessionReads: browserFacts.sessionReads,
      sessionWrites: browserFacts.sessionWrites,
      fetchReads: browserFacts.fetchReads,
    });
  }
  rows.sort((left, right) => left.file.localeCompare(right.file));
  return rows;
}

function health() {
  return {
    ok: !closed && !unavailable,
    compiler: version ?? null,
    capabilities,
    memoryBytes: memoryBytes(true),
  };
}

const lines = readline.createInterface({ input: process.stdin, terminal: false });
lines.on("line", (line) => {
  if (!line.trim()) return;
  let request;
  try {
    request = JSON.parse(line);
  } catch {
    send({ status: "error", reason: "invalid JSON request" });
    return;
  }
  const id = request.id;
  try {
    if (request.op === "health") {
      send({ id, status: "ok", health: health() });
      return;
    }
    if (request.op === "close") {
      closed = true;
      send({ id, status: "ok" });
      lines.close();
      try {
        api?.close?.();
      } catch {}
      process.exit(0);
    }
    if (request.op === "inspectFiles") {
      if (unavailable) throw Error(unavailable);
      const files = inspectFiles(request);
      send({
        id,
        status: "ok",
        compiler: version,
        files,
        memoryBytes: memoryBytes(),
      });
      return;
    }
    if (request.op === "inspectProgramFiles") {
      if (unavailable) throw Error(unavailable);
      const files = inspectProgramFiles(request);
      send({
        id,
        status: "ok",
        compiler: version,
        files,
        memoryBytes: memoryBytes(),
      });
      return;
    }
    if (request.op !== "query") {
      send({ id, status: "error", reason: "unknown operation" });
      return;
    }
    if (unavailable) throw Error(unavailable);
    const inputTypes = queryTypes(request);
    send({
      id,
      status: "ok",
      compiler: version,
      inputTypes,
      diagnostics: [],
      memoryBytes: memoryBytes(),
    });
  } catch (error) {
    send({
      id,
      status: "error",
      reason: String(error),
      memoryBytes: memoryBytes(),
    });
  }
});
lines.on("close", () => {
  closed = true;
  try {
    api?.close?.();
  } catch {}
});
