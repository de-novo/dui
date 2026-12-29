// The parts of a file that hold only types, where another parser found an error. The file itself
// is correct TypeScript, so leaving these parts out keeps the program.
import { SyntaxKind } from "./compiler.mjs";
import { hasDeclareModifier, nodeStart } from "./syntax.mjs";
import { clampPosition } from "./text.mjs";

function isWholeTypeOnly(sf: any, node: any) {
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

// Keep compiler positions in UTF-16. Rust checks parser errors against these
// candidates using the text of this exact snapshot, including unsaved changes.
export function typeCandidates(sf: any) {
  const candidates: object[] = [];
  const endOf = (node: any) => clampPosition(node.end, sf.text.length);
  const visit = (node: any) => {
    if (!node) return;
    const start = nodeStart(sf, node);
    const end = endOf(node);
    const kind = SyntaxKind[node.kind] ?? String(node.kind);
    if (isWholeTypeOnly(sf, node)) {
      candidates.push({ start, end, kind });
      return;
    }
    if (
      (node.kind === SyntaxKind.AsExpression || node.kind === SyntaxKind.SatisfiesExpression) &&
      node.type &&
      node.expression
    ) {
      candidates.push({ start: endOf(node.expression), end: endOf(node.type), kind });
      visit(node.expression);
      return;
    }
    if (node.type)
      candidates.push({
        start,
        end: endOf(node.type),
        annotationStart: nodeStart(sf, node.type),
        kind: kind + ".type",
      });
    for (const list of ["typeArguments", "typeParameters"]) {
      const items = node[list];
      if (Array.isArray(items) && items.length)
        candidates.push({
          start,
          end,
          kind: kind + "." + list,
          arguments: [nodeStart(sf, items[0]), endOf(items.at(-1))],
        });
    }
    node.forEachChild?.((child: any) => {
      if (child !== node.type) visit(child);
    });
  };
  visit(sf);
  return { text: sf.text, candidates };
}
