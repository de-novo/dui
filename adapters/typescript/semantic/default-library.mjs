// Which symbols are declarations of the default library, so of the platform itself.
import { SyntaxKind } from "./compiler.mjs";
import { declarationNode, isConstIdentifierDeclaration, unwrapExpression } from "./syntax.mjs";

const defaultLibraryCache = new Map();

export function declarationIsDefaultLibrary(program, declaration) {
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

// True when the checker symbol is `owner.member` declared in the default library.
export function isDefaultLibraryMember(program, symbol, read) {
  return Boolean(
    symbol &&
      read.members.includes(symbol.name) &&
      symbolIsDefaultLibrary(program, symbol) &&
      (read.owner === undefined || symbolParentName(symbol) === read.owner),
  );
}

export function symbolAt(checker, node) {
  if (!node) return undefined;
  try {
    const target = node.kind === SyntaxKind.PropertyAccessExpression ? node.name : node;
    return checker.getSymbolAtLocation(target) ?? undefined;
  } catch {
    return undefined;
  }
}

export function symbolKey(symbol) {
  if (!symbol) return undefined;
  return symbol.id !== undefined ? symbol.id : symbol;
}

// Follow an expression to the default-library global it denotes: the global itself,
// `window.x` / `globalThis.x`, or a `const` binding initialized with one of those.
export function defaultLibraryGlobal(program, checker, expression, depth = 0) {
  if (!expression || depth > 4) return undefined;
  const node = unwrapExpression(expression);
  if (node?.kind !== SyntaxKind.Identifier && node?.kind !== SyntaxKind.PropertyAccessExpression) {
    return undefined;
  }
  const symbol = symbolAt(checker, node);
  if (!symbol) return undefined;
  if (symbolIsDefaultLibrary(program, symbol)) return symbol.name;
  if (node.kind !== SyntaxKind.Identifier) return undefined;
  const declaration = declarationNode(symbol.valueDeclaration);
  if (!isConstIdentifierDeclaration(declaration)) return undefined;
  return defaultLibraryGlobal(program, checker, declaration.initializer, depth + 1);
}
