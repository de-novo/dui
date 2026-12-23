// The parts of a file that hold only types, where another parser found an error. The file itself
// is correct TypeScript, so leaving these parts out keeps the program.
import { SyntaxKind } from "./compiler.mjs";
import { hasDeclareModifier, nodeStart } from "./syntax.mjs";
import { byteToPosition, clampPosition } from "./text.mjs";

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

function errorPositions(bytesAt, byteRanges) {
  const data = { bytesAt };
  return byteRanges
    .filter((pair) => Array.isArray(pair) && pair.length === 2)
    .map(([startByte, endByte]) => {
      const start = byteToPosition(data, startByte);
      const end = byteToPosition(data, endByte);
      return start <= end ? [start, end] : [end, start];
    });
}

function isWholeTypeOnly(sf, node) {
  switch (node.kind) {
    case SyntaxKind.TypeAliasDeclaration:
    case SyntaxKind.InterfaceDeclaration:
      return true;
    case SyntaxKind.ExportDeclaration:
    case SyntaxKind.ImportEqualsDeclaration:
      if (node.isTypeOnly) return true;
      break;
    case SyntaxKind.ImportDeclaration:
      if (node.importClause?.isTypeOnly) return true;
      break;
    case SyntaxKind.ModuleDeclaration:
      if (sf.isDeclarationFile) return true;
      break;
  }
  return hasDeclareModifier(node);
}

/** The `<…>` around a list of type arguments or parameters. */
function bracketRange(sf, items, start, end) {
  if (!Array.isArray(items) || !items.length) return undefined;
  const open = findCharBackward(sf.text, nodeStart(sf, items[0]), start, "<");
  const close = findCharForward(sf.text, clampPosition(items.at(-1).end, sf.text.length), end, ">");
  return open >= 0 && close >= 0 ? [open, close + 1] : undefined;
}

function mergeRegions(regions) {
  regions.sort((a, b) => a.start - b.start || b.end - a.end);
  const merged = [];
  for (const region of regions) {
    const previous = merged.at(-1);
    if (previous && region.start <= previous.end) previous.end = Math.max(previous.end, region.end);
    else merged.push({ ...region });
  }
  return merged;
}

export function findTypeOnlyRegions(sf, bytesAt, rawErrorRanges) {
  const errorRanges = errorPositions(bytesAt, rawErrorRanges);
  if (!errorRanges.length) return [];
  const textLen = sf.text.length;
  const matched = [];
  const pushIfOverlaps = (rawStart, rawEnd, kind) => {
    const start = clampPosition(rawStart, textLen);
    const end = clampPosition(rawEnd, textLen);
    if (start < end && rangeOverlapsAny(start, end, errorRanges)) matched.push({ start, end, kind });
  };

  const visit = (node) => {
    if (!node) return;
    const start = nodeStart(sf, node);
    const end = clampPosition(node.end, textLen);
    if (!rangeOverlapsAny(start, end, errorRanges)) return;
    const kindName = SyntaxKind[node.kind] ?? String(node.kind);
    if (isWholeTypeOnly(sf, node)) {
      pushIfOverlaps(start, end, kindName);
      return;
    }
    if (
      (node.kind === SyntaxKind.AsExpression || node.kind === SyntaxKind.SatisfiesExpression) &&
      node.type &&
      node.expression
    ) {
      pushIfOverlaps(node.expression.end, node.type.end, kindName);
      visit(node.expression);
      return;
    }
    if (node.type) {
      const typeStart = nodeStart(sf, node.type);
      const typeEnd = clampPosition(node.type.end, textLen);
      if (rangeOverlapsAny(typeStart, typeEnd, errorRanges)) {
        const colon = findCharBackward(sf.text, typeStart, start, ":");
        if (colon >= 0) pushIfOverlaps(colon, typeEnd, `${kindName}.type`);
      }
    }
    for (const list of ["typeArguments", "typeParameters"]) {
      const brackets = bracketRange(sf, node[list], start, end);
      if (brackets) pushIfOverlaps(...brackets, `${kindName}.${list}`);
    }
    if (typeof node.forEachChild === "function") {
      node.forEachChild((child) => {
        if (child !== node.type) visit(child);
      });
    }
  };
  visit(sf);
  return mergeRegions(matched).map((region) => ({
    start: bytesAt[region.start],
    end: bytesAt[region.end],
    kind: region.kind,
  }));
}
