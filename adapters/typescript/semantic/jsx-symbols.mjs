// The package and export each component tag of a file stands for.
import { SyntaxKind } from "./compiler.mjs";
import {
  isNodeModulesPath,
  matchesCompilerPaths,
  packageNameFromExternalPath,
} from "./modules.mjs";
import { isConstList, nodeStart, unwrapExpression } from "./syntax.mjs";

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

function collectNonIntrinsicJsxTags(sf) {
  if (!/\.[cm]?[jt]sx$/i.test(sf.fileName ?? "")) return [];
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

const MAX_DEPTH = 16;

function moduleSpecifier(declaration, kind) {
  return declaration?.kind === kind ? declaration.moduleSpecifier : null;
}

/** Follows symbols of one project through its own files to the package they come from. The caches
 * hold the answers of one request. */
class SymbolOrigins {
  #project;
  #checker;
  #program;
  #symbolCache;
  #specCache;

  constructor(fileProject, symbolCache, specCache) {
    this.#project = fileProject;
    this.#checker = fileProject.checker;
    this.#program = fileProject.program;
    this.#symbolCache = symbolCache;
    this.#specCache = specCache;
  }

  #isExternalFile(path) {
    const sf = path ? this.#program.getSourceFile?.(path) : undefined;
    return sf
      ? Boolean(this.#program.isSourceFileFromExternalLibrary?.(sf))
      : isNodeModulesPath(path);
  }

  #looksExternal(spec) {
    return (
      !spec.startsWith(".") &&
      !spec.startsWith("/") &&
      !matchesCompilerPaths(this.#project.compilerOptions, spec)
    );
  }

  #isExternalModule(specNode) {
    const spec = specNode?.text;
    if (typeof spec !== "string" || !spec) return false;
    const ownerPath = specNode.getSourceFile?.()?.fileName ?? "";
    const cacheKey = `${ownerPath}\0${spec}`;
    if (this.#specCache.has(cacheKey)) return this.#specCache.get(cacheKey);
    let external = false;
    try {
      const symbol = this.#checker.getSymbolAtLocation(specNode);
      const target = symbol?.valueDeclaration ?? symbol?.declarations?.[0];
      if (target?.kind === SyntaxKind.SourceFile) external = this.#isExternalFile(target.path);
      else if (target?.kind === SyntaxKind.ModuleDeclaration) external = true;
      else external = this.#looksExternal(spec);
    } catch {
      external = this.#looksExternal(spec);
    }
    this.#specCache.set(cacheKey, external);
    return external;
  }

  #member(access, depth) {
    const member = access.name?.text;
    if (typeof member !== "string" || !member) return null;
    const base = this.expression(access.expression, depth);
    if (!base) return null;
    return { module: base.module, symbol: base.symbol === "*" ? member : `${base.symbol}.${member}` };
  }

  expression(expr, depth) {
    if (!expr || depth > MAX_DEPTH) return null;
    const node = unwrapExpression(expr);
    if (node?.kind === SyntaxKind.PropertyAccessExpression) {
      const member = this.#member(node, depth + 1);
      if (member) return member;
    } else if (node?.kind !== SyntaxKind.Identifier) {
      return null;
    }
    const symbol = this.#checker.getSymbolAtLocation(node);
    return symbol ? this.symbol(symbol, depth + 1) : null;
  }

  #nextAlias(symbol) {
    if (typeof this.#checker.getImmediateAliasedSymbol !== "function") return null;
    try {
      const aliased = this.#checker.getImmediateAliasedSymbol(symbol);
      if (!aliased || this.#checker.isUnknownSymbol?.(aliased)) return null;
      return aliased;
    } catch {
      return null;
    }
  }

  #followAlias(symbol, depth) {
    const next = this.#nextAlias(symbol);
    return next ? this.symbol(next, depth + 1) : null;
  }

  symbol(symbol, depth) {
    if (!symbol || depth > MAX_DEPTH || this.#checker.isUnknownSymbol?.(symbol)) return null;
    if (this.#symbolCache.has(symbol.id)) return this.#symbolCache.get(symbol.id);
    // A symbol that leads back to itself has no origin.
    this.#symbolCache.set(symbol.id, null);
    const handle = symbol.valueDeclaration ?? symbol.declarations?.[0];
    const declaration = handle?.resolve?.();
    const resolved = declaration ? this.#declaration(symbol, handle, declaration, depth) : null;
    this.#symbolCache.set(symbol.id, resolved);
    return resolved;
  }

  /** What a name from another module stands for: that export of a package, or the symbol behind it
   * in a file of the project. */
  #imported(symbol, specNode, exportName, depth) {
    if (specNode?.text && exportName && this.#isExternalModule(specNode)) {
      return { module: specNode.text, symbol: exportName };
    }
    return this.#followAlias(symbol, depth);
  }

  #exportSpecifier(symbol, node, depth) {
    const specNode = moduleSpecifier(node.parent?.parent, SyntaxKind.ExportDeclaration);
    const exportName = node.propertyName?.text ?? node.name?.text;
    if (specNode?.text && exportName) return this.#imported(symbol, specNode, exportName, depth);
    const local =
      (typeof this.#checker.getExportSpecifierLocalTargetSymbol === "function"
        ? this.#checker.getExportSpecifierLocalTargetSymbol(node)
        : null) ?? this.#nextAlias(symbol);
    return local ? this.symbol(local, depth + 1) : null;
  }

  #declaration(symbol, handle, node, depth) {
    const importSpecifier = (declaration) =>
      moduleSpecifier(declaration, SyntaxKind.ImportDeclaration);
    switch (node.kind) {
      case SyntaxKind.ImportSpecifier: {
        const specNode = importSpecifier(node.parent?.parent?.parent);
        return this.#imported(symbol, specNode, node.propertyName?.text ?? node.name?.text, depth);
      }
      case SyntaxKind.ImportClause:
        return this.#imported(symbol, importSpecifier(node.parent), "default", depth);
      case SyntaxKind.NamespaceImport: {
        const specNode = importSpecifier(node.parent?.parent);
        return specNode?.text && this.#isExternalModule(specNode)
          ? { module: specNode.text, symbol: "*" }
          : null;
      }
      case SyntaxKind.ExportSpecifier:
        return this.#exportSpecifier(symbol, node, depth);
    }
    const path = handle.path ?? node.getSourceFile?.()?.fileName ?? "";
    const external = this.#isExternalFile(path);
    if (!external && node.kind === SyntaxKind.ExportAssignment) {
      return node.isExportEquals ? null : this.expression(node.expression, depth + 1);
    }
    if (!external && node.kind === SyntaxKind.VariableDeclaration) {
      return isConstList(node.parent) ? this.expression(node.initializer, depth + 1) : null;
    }
    if (typeof symbol.name !== "string" || !symbol.name) return null;
    const module =
      enclosingAmbientModule(node) ?? (external ? packageNameFromExternalPath(path) : null);
    return module ? { module, symbol: symbol.name } : null;
  }

  /** The origin of a tag; `symbol` is what the checker finds at the tag itself. */
  tag(tagName, symbol) {
    const member =
      tagName.kind === SyntaxKind.PropertyAccessExpression ? this.#member(tagName, 0) : null;
    return member ?? (symbol ? this.symbol(symbol, 0) : null);
  }
}

export function resolveFileJsxSymbols(fileProject, sf, bytesAt, symbolCache, specCache) {
  const { checker } = fileProject;
  if (typeof checker?.getSymbolAtLocation !== "function") return {};
  const tags = collectNonIntrinsicJsxTags(sf);
  if (!tags.length) return {};
  const origins = new SymbolOrigins(fileProject, symbolCache, specCache);
  const symbols = checker.getSymbolAtLocation(tags);
  const jsxSymbols = {};
  for (const [index, tag] of tags.entries()) {
    const origin = origins.tag(tag, symbols[index]);
    if (origin?.module && origin.symbol && origin.symbol !== "*") {
      jsxSymbols[String(bytesAt[nodeStart(sf, tag)])] = origin;
    }
  }
  return jsxSymbols;
}
