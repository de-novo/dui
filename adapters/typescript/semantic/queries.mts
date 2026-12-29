import type { Checker, Type } from "typescript/sync";
import type { ProjectSession, Refresh } from "./project.mts";
// The checked types of source ranges.
import { resolve } from "node:path";
import { root, TypeFlags } from "./compiler.mjs";
import { describeType } from "./shapes.mjs";
import { byteToPosition, fileData, isIdentifierText, rangeData } from "./text.mjs";

function propertyTypeOf(checker: Checker, type: Type | undefined, name: unknown) {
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

function typeAtPositions(checker: Checker, file: string, positions: number[]) {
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

type Range = { start: number; end: number; name?: string | null; prop: boolean };
export type Batch = { file: string; ranges: Range[] };

export function queryTypes(session: ProjectSession, request: Refresh & { queries: Batch[] }) {
  const { checker } = session.open(request);
  const inputTypes = [];
  for (const batch of request.queries) {
    const file = resolve(root, batch.file);
    const data = fileData(file);
    if (!data) {
      inputTypes.push(...batch.ranges.map(() => null));
      continue;
    }
    const positioned = batch.ranges.map((query) => {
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
      if (query.prop && !directBinding) {
        type = propertyTypeOf(checker, type, query.name) ?? type;
      }
      inputTypes.push({
        type: type ? checker.typeToString(type) : undefined,
        shape: type ? describeType(checker, type, 0, undefined, new Set()) : undefined,
        targetIdentifier: directBinding,
      });
    }
  }
  return inputTypes;
}
