// The checked types of source ranges.
import { resolve } from "node:path";
import { root, TypeFlags } from "./compiler.mjs";
import { describeType } from "./shapes.mjs";
import { byteToPosition, fileData, isIdentifierText, rangeData } from "./text.mjs";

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

export function queryTypes(session, request) {
  const { checker } = session.open(request);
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
