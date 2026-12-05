// Long-lived official-compiler semantic service for schema-v1 slot overlays.
// The service is JSON-lines over stdin/stdout. It never executes project code and
// all type answers come from the project's installed TypeScript 7 compiler.
import { spawnSync } from "node:child_process";
import { readFileSync, statSync, writeSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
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

async function importProjectExport(part) {
  try {
    const resolved = require.resolve(`typescript/unstable/${part}`);
    return await import(pathToFileURL(resolved).href);
  } catch {
    return null;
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

function memoryBytes() {
  let total = process.memoryUsage().rss;
  if (process.platform === "win32") return total;
  const ps = spawnSync("ps", ["-eo", "pid=,ppid=,rss="], {
    encoding: "utf8",
    timeout: 1000,
  });
  if (ps.error || ps.status !== 0) return total;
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
const sync = await importProjectExport("sync");
const capabilities = [];
function capability(name, present) {
  if (present) capabilities.push(name);
  return present;
}
const checkerPrototype = sync?.Checker?.prototype;
const missing = [];
for (const [name, present] of [
  ["typescript/unstable/sync", Boolean(sync?.API)],
  ["API.updateSnapshot", typeof sync?.API?.prototype?.updateSnapshot === "function"],
  ["Checker.getTypeAtPosition", typeof checkerPrototype?.getTypeAtPosition === "function"],
  ["Checker.getTypeOfSymbol", typeof checkerPrototype?.getTypeOfSymbol === "function"],
  ["Checker.typeToString", typeof checkerPrototype?.typeToString === "function"],
  ["Checker.getPropertiesOfType", typeof checkerPrototype?.getPropertiesOfType === "function"],
  ["Checker.getIndexInfosOfType", typeof checkerPrototype?.getIndexInfosOfType === "function"],
  ["Checker.getSignaturesOfType", typeof checkerPrototype?.getSignaturesOfType === "function"],
  ["Checker.isArrayType", typeof checkerPrototype?.isArrayType === "function"],
  ["Checker.getTypeArguments", typeof checkerPrototype?.getTypeArguments === "function"],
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
const fileDataCache = new Map();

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

function openProject(fileChanges, invalidateAll) {
  if (!api) throw Error("compiler service unavailable");
  if (project && !fileChanges?.length && !invalidateAll) return project;
  const params = project
    ? invalidateAll
      ? { fileChanges: { invalidateAll: true } }
      : { fileChanges: { changed: fileChanges ?? [] } }
    : { openProjects: [tsconfig] };
  const next = api.updateSnapshot(params);
  const nextProject = next.getProject(tsconfig);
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

function health() {
  return {
    ok: !closed && !unavailable,
    compiler: version ?? null,
    capabilities,
    memoryBytes: memoryBytes(),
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
