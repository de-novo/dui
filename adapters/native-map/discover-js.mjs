// Discover source declarations without loading the application's modules.
import { Buffer } from "node:buffer";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, extname, join, relative, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";

const extensions = [".tsx", ".ts", ".jsx", ".js", ".mts", ".mjs", ".cts", ".cjs"];
const slash = (value) => value.split(sep).join("/");
const ignored = new Set([
  "node_modules",
  "dist",
  "build",
  "coverage",
  "android",
  "ios",
  "__tests__",
  "__mocks__",
  "test",
  "tests",
  "e2e",
]);

function* sourceFiles(dir, expo) {
  for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) =>
    compare(a.name, b.name),
  )) {
    if (entry.name.startsWith(".")) continue;
    const file = join(dir, entry.name);
    if (entry.isDirectory() && !(expo ? entry.name === "node_modules" : ignored.has(entry.name))) {
      yield* sourceFiles(file, expo);
    } else if (
      entry.isFile() &&
      extensions.includes(extname(file)) &&
      !/\.d\.[cm]?ts$/.test(file) &&
      !/\.(?:spec|test|stories)\.[^.]+$/.test(file)
    )
      yield file;
  }
}

function compare(a, b) {
  return a < b ? -1 : a > b ? 1 : 0;
}

// The TypeScript 7 API reads ASTs from a program snapshot. Give it only the
// collected sources and a private in-memory config so imports are never loaded.
async function syntax(root, files) {
  const req = createRequire(join(root, "package.json"));
  const pkg = req("typescript/package.json");
  if (pkg.name !== "typescript")
    throw Error("The project's official typescript package is required");
  if (pkg.version.startsWith("6.")) {
    const ts = req("typescript");
    return {
      K: ts.SyntaxKind,
      constFlag: ts.NodeFlags.Const,
      file(path) {
        const sf = ts.createSourceFile(
          path,
          readFileSync(path, "utf8"),
          ts.ScriptTarget.Latest,
          true,
        );
        return sf.parseDiagnostics.length ? undefined : sf;
      },
      close() {},
    };
  }
  if (!pkg.version.startsWith("7."))
    throw Error("Unsupported TypeScript syntax API " + pkg.version);
  const apiSpecifier = (part) => {
    const exportsMap = pkg.exports;
    if (!exportsMap || typeof exportsMap !== "object") return null;
    if (Object.prototype.hasOwnProperty.call(exportsMap, `./${part}`)) return `typescript/${part}`;
    if (Object.prototype.hasOwnProperty.call(exportsMap, `./unstable/${part}`)) {
      return `typescript/unstable/${part}`;
    }
    return null;
  };
  const load = (name) => {
    const specifier = apiSpecifier(name);
    if (!specifier) {
      throw Error(`installed TypeScript does not expose typescript/${name} or typescript/unstable/${name}`);
    }
    return import(pathToFileURL(req.resolve(specifier)).href);
  };
  const [{ API }, { SyntaxKind, NodeFlags }] = await Promise.all([load("sync"), load("ast")]);
  const virtual = "/__dui_native_inventory__";
  const config = virtual + "/tsconfig.json";
  const ids = new Map(files.map((file, i) => [file, virtual + "/s" + i + extname(file)]));
  const paths = new Map([...ids].map(([path, id]) => [id, path]));
  const configText = JSON.stringify({
    compilerOptions: { allowJs: true, jsx: "preserve", noLib: true, noResolve: true, types: [] },
    files: [...paths.keys()],
  });
  const virtualFiles = () => [config, ...paths.keys()];
  const api = new API({
    cwd: virtual,
    fs: {
      readFile: (p) =>
        p === config ? configText : paths.has(p) ? readFileSync(paths.get(p), "utf8") : undefined,
      fileExists: (p) => p === config || paths.has(p),
      directoryExists: (p) => p === virtual,
      getAccessibleEntries: (p) =>
        p === virtual
          ? {
              files: virtualFiles().map((file) => file.slice(virtual.length + 1)),
              directories: [],
              symlinks: undefined,
            }
          : { files: [], directories: [], symlinks: undefined },
      realpath: (p) => p,
      stat: (p) => {
        const text = p === config ? configText : paths.has(p) ? readFileSync(paths.get(p), "utf8") : undefined;
        return text === undefined
          ? undefined
          : { mode: 0o100644, size: Buffer.byteLength(text), mtime: new Date(0) };
      },
      writeFile: () => {},
      removeFile: () => {},
    },
  });
  try {
    const params = { openProjects: [config] };
    const snapshot =
      typeof api.createSnapshot === "function" ? api.createSnapshot(params) : api.updateSnapshot(params);
    const project =
      typeof snapshot.getConfiguredProject === "function"
        ? snapshot.getConfiguredProject(config)
        : snapshot.getProject(config);
    const program = project?.program;
    if (!program) throw Error("TypeScript could not open the source inventory");
    return {
      K: SyntaxKind,
      constFlag: NodeFlags.Const,
      file(path) {
        const id = ids.get(path);
        const sf = program.getSourceFile(id);
        return sf && !program.getSyntacticDiagnostics(id).length ? sf : undefined;
      },
      close() {
        snapshot.dispose();
        api.close();
      },
    };
  } catch (error) {
    api.close();
    throw error;
  }
}

function lineOf(sf, node) {
  return sf.getLineAndCharacterOfPosition(node.getStart(sf)).line + 1;
}

function collapseText(text, max = 160) {
  const clean = text.replace(/\s+/g, " ").trim();
  return clean.length > max ? clean.slice(0, max - 1) + "…" : clean;
}

function screenRef(screen) {
  return {
    path: screen.path,
    name: screen.name,
    source: screen.source,
    line: screen.line,
  };
}

function screenKey(ref) {
  return `${ref.path}\0${ref.name}\0${ref.source}\0${ref.line}`;
}

function collectReachableFiles(root, initialFiles) {
  const collected = new Set(initialFiles);
  const queue = [...initialFiles];
  const rootPrefix = root.endsWith(sep) ? root : root + sep;
  const specPattern = /(?:from\s+|import\s*\(\s*)["'](\.[^"']+)["']/g;

  function tryResolve(fromFile, spec) {
    const baseDir = dirname(fromFile);
    const raw = resolve(baseDir, spec);
    const stems = [raw];
    if (/\.[cm]?js$/.test(raw)) {
      const noExt = raw.slice(0, -extname(raw).length);
      stems.push(noExt);
    }
    for (const prefix of stems) {
      const candidates = [
        prefix,
        ...extensions.map((x) => prefix + x),
        ...extensions.map((x) => join(prefix, "index" + x)),
      ];
      for (const candidate of candidates) {
        if (!candidate.startsWith(rootPrefix)) continue;
        if (
          /\.web\.[^.]+$/.test(candidate) ||
          /\.d\.[cm]?ts$/.test(candidate) ||
          /\.(?:spec|test|stories)\.[^.]+$/.test(candidate)
        )
          continue;
        const relParts = relative(root, candidate).split(sep);
        if (relParts.some((part) => part.startsWith(".") || ignored.has(part))) continue;
        if (existsSync(candidate) && statSync(candidate).isFile()) return candidate;
      }
    }
    return undefined;
  }

  for (let i = 0; i < queue.length; i++) {
    const file = queue[i];
    let text;
    try {
      text = readFileSync(file, "utf8");
    } catch {
      continue;
    }
    specPattern.lastIndex = 0;
    let match;
    while ((match = specPattern.exec(text)) !== null) {
      const resolved = tryResolve(file, match[1]);
      if (resolved && !collected.has(resolved)) {
        collected.add(resolved);
        queue.push(resolved);
      }
    }
  }
  return [...collected].sort(compare);
}

function createModuleGraph(root, files, parser, report) {
  const K = parser.K;
  const fileSet = new Set(files);
  const modules = new Map();

  function unwrap(n) {
    while (
      n &&
      [
        K.ParenthesizedExpression,
        K.AsExpression,
        K.SatisfiesExpression,
        K.TypeAssertionExpression,
        K.NonNullExpression,
      ].includes(n.kind)
    )
      n = n.expression;
    return n;
  }

  function unwrapComponent(n) {
    n = unwrap(n);
    while (n && n.kind === K.CallExpression && n.arguments.length >= 1) {
      const callee = unwrap(n.expression);
      const name =
        callee?.kind === K.Identifier
          ? callee.text
          : callee?.kind === K.PropertyAccessExpression
            ? callee.name?.text
            : undefined;
      if (name === "memo" || name === "forwardRef") {
        n = unwrap(n.arguments[0]);
      } else {
        break;
      }
    }
    return n;
  }

  function string(n) {
    n = unwrap(n);
    if (n && [K.StringLiteral, K.NoSubstitutionTemplateLiteral].includes(n.kind)) return n.text;
  }

  function member(obj, key) {
    return unwrap(obj)?.properties?.findLast((p) => p.name?.text === key)?.initializer;
  }

  function localFile(mod, spec) {
    if (!spec || !spec.startsWith(".")) return;
    const raw = resolve(dirname(mod.file), spec);
    const stems = [raw];
    if (/\.[cm]?js$/.test(raw)) stems.push(raw.slice(0, -extname(raw).length));
    for (const prefix of stems) {
      const found = [
        prefix,
        ...extensions.map((x) => prefix + x),
        ...extensions.map((x) => join(prefix, "index" + x)),
      ].find((p) => fileSet.has(p));
      if (found) return found;
    }
  }

  function moduleFor(file) {
    if (modules.has(file)) return modules.get(file);
    const sf = parser.file(file);
    if (!sf) {
      report.warn("Cannot parse " + slash(relative(root, file)));
      return;
    }
    const mod = {
      sf,
      file,
      source: slash(relative(root, file)),
      vars: new Map(),
      decls: new Map(),
      imports: new Map(),
      exports: new Map(),
      localExports: new Map(),
      starExports: [],
      namespaces: new Map(),
      factories: new Set(),
    };
    modules.set(file, mod);
    for (const stmt of sf.statements) {
      const spec = stmt.moduleSpecifier?.text;
      if (stmt.kind === K.ImportDeclaration && !stmt.importClause?.isTypeOnly) {
        const defaultName = stmt.importClause?.name?.text;
        if (defaultName) mod.imports.set(defaultName, [spec, "default"]);
        const named = stmt.importClause?.namedBindings;
        if (named?.kind === K.NamespaceImport) mod.namespaces.set(named.name.text, spec);
        for (const el of named?.elements ?? []) {
          if (!el.isTypeOnly)
            mod.imports.set(el.name.text, [spec, (el.propertyName ?? el.name).text]);
        }
      }
      if (stmt.kind === K.ExportDeclaration && !stmt.isTypeOnly) {
        if (spec) {
          if (!stmt.exportClause) {
            mod.starExports.push(spec);
          } else {
            for (const el of stmt.exportClause.elements ?? []) {
              if (!el.isTypeOnly)
                mod.exports.set(el.name.text, [spec, (el.propertyName ?? el.name).text]);
            }
          }
        } else {
          for (const el of stmt.exportClause?.elements ?? []) {
            if (!el.isTypeOnly)
              mod.localExports.set(el.name.text, (el.propertyName ?? el.name).text);
          }
        }
      }
      if (stmt.kind === K.ExportAssignment && !stmt.isExportEquals) {
        const expr = unwrapComponent(stmt.expression);
        if (expr?.kind === K.Identifier) {
          mod.localExports.set("default", expr.text);
        } else if (expr) {
          mod.decls.set("default", expr);
          mod.localExports.set("default", "default");
        }
      }
      const isExport = stmt.modifiers?.some((m) => m.kind === K.ExportKeyword);
      const isDefault = stmt.modifiers?.some((m) => m.kind === K.DefaultKeyword);
      if (stmt.kind === K.FunctionDeclaration || stmt.kind === K.ClassDeclaration) {
        if (stmt.name) {
          mod.decls.set(stmt.name.text, stmt);
          if (isExport) mod.localExports.set(stmt.name.text, stmt.name.text);
          if (isDefault) mod.localExports.set("default", stmt.name.text);
        } else if (isDefault) {
          mod.decls.set("default", stmt);
          mod.localExports.set("default", "default");
        }
      }
      if (stmt.kind === K.VariableStatement && stmt.declarationList) {
        const isConst = Boolean(stmt.declarationList.flags & parser.constFlag);
        for (const d of stmt.declarationList.declarations) {
          if (d.name.kind === K.Identifier && d.initializer) {
            if (isConst) mod.vars.set(d.name.text, d.initializer);
            mod.decls.set(d.name.text, unwrapComponent(d.initializer));
            if (isExport) mod.localExports.set(d.name.text, d.name.text);
          }
        }
      }
    }
    // A custom navigator often delegates to the public createNavigatorFactory.
    // Only accept direct returns from the wrapper itself.
    function delegates(expr) {
      const outer = unwrap(expr);
      const inner = unwrap(outer?.expression);
      if (outer?.kind !== K.CallExpression || inner?.kind !== K.CallExpression) return false;
      const binding = mod.imports.get(inner.expression.text);
      return binding?.[0] === "@react-navigation/native" && binding[1] === "createNavigatorFactory";
    }
    for (const s of sf.statements) {
      if (
        s.kind === K.FunctionDeclaration &&
        s.name &&
        s.body?.statements.some((st) => st.kind === K.ReturnStatement && delegates(st.expression))
      ) {
        mod.factories.add(s.name.text);
      }
    }
    return mod;
  }

  function resolveExternalFromExport(mod, exportName, seen = new Set()) {
    const key = mod.file + "#" + exportName;
    if (seen.has(key)) return undefined;
    seen.add(key);
    const reexport = mod.exports.get(exportName);
    if (reexport) {
      const [spec, imported] = reexport;
      if (!spec.startsWith(".")) return [spec, imported];
      const file = localFile(mod, spec);
      if (!file) return undefined;
      const next = moduleFor(file);
      return next ? resolveExternalFromExport(next, imported, seen) : undefined;
    }
    const local = mod.localExports.get(exportName);
    if (local) {
      const imp = mod.imports.get(local);
      if (imp) {
        const [spec, imported] = imp;
        if (!spec.startsWith(".")) return [spec, imported];
        const file = localFile(mod, spec);
        if (!file) return undefined;
        const next = moduleFor(file);
        return next ? resolveExternalFromExport(next, imported, seen) : undefined;
      }
    }
    for (const spec of mod.starExports) {
      if (!spec.startsWith(".")) continue;
      const file = localFile(mod, spec);
      if (!file) continue;
      const next = moduleFor(file);
      const found = next ? resolveExternalFromExport(next, exportName, seen) : undefined;
      if (found) return found;
    }
    return undefined;
  }

  function resolveExternal(mod, expr) {
    expr = unwrap(expr);
    if (!expr) return undefined;
    if (expr.kind === K.PropertyAccessExpression && expr.expression?.kind === K.Identifier) {
      const ns = mod.namespaces.get(expr.expression.text);
      if (ns) {
        if (!ns.startsWith(".")) return [ns, expr.name.text];
        const file = localFile(mod, ns);
        const next = file ? moduleFor(file) : undefined;
        return next ? resolveExternalFromExport(next, expr.name.text) : undefined;
      }
    }
    if (expr.kind !== K.Identifier) return undefined;
    const imp = mod.imports.get(expr.text);
    if (!imp) return undefined;
    const [spec, imported] = imp;
    if (!spec.startsWith(".")) return [spec, imported];
    const file = localFile(mod, spec);
    const next = file ? moduleFor(file) : undefined;
    return next ? resolveExternalFromExport(next, imported) : undefined;
  }

  function resolveExportDecl(mod, exportName, seen = new Set()) {
    const key = mod.file + "#" + exportName;
    if (seen.has(key)) return undefined;
    seen.add(key);
    const local = mod.localExports.get(exportName);
    if (local) {
      if (mod.decls.has(local)) {
        const node = mod.decls.get(local);
        if (node?.kind === K.Identifier) {
          return resolveLocalDecl(mod, node, seen);
        }
        return { mod, name: local === "default" ? exportName : local, node };
      }
      const imp = mod.imports.get(local);
      if (imp) {
        const file = localFile(mod, imp[0]);
        const next = file ? moduleFor(file) : undefined;
        if (next) return resolveExportDecl(next, imp[1], seen);
      }
    }
    const reexport = mod.exports.get(exportName);
    if (reexport) {
      const file = localFile(mod, reexport[0]);
      const next = file ? moduleFor(file) : undefined;
      if (next) return resolveExportDecl(next, reexport[1], seen);
    }
    for (const spec of mod.starExports) {
      const file = localFile(mod, spec);
      const next = file ? moduleFor(file) : undefined;
      const found = next ? resolveExportDecl(next, exportName, seen) : undefined;
      if (found) return found;
    }
    return undefined;
  }

  function resolveLocalDecl(mod, expr, seen = new Set()) {
    expr = unwrapComponent(expr);
    if (!expr) return undefined;
    if (
      expr.kind === K.ArrowFunction ||
      expr.kind === K.FunctionExpression ||
      expr.kind === K.FunctionDeclaration
    ) {
      return { mod, name: expr.name?.text ?? "<inline>", node: expr };
    }
    if (expr.kind === K.PropertyAccessExpression && expr.expression?.kind === K.Identifier) {
      const ns = mod.namespaces.get(expr.expression.text);
      if (ns) {
        const file = localFile(mod, ns);
        const next = file ? moduleFor(file) : undefined;
        return next ? resolveExportDecl(next, expr.name.text, seen) : undefined;
      }
    }
    if (expr.kind !== K.Identifier) return undefined;
    const key = mod.file + "@local:" + expr.text;
    if (seen.has(key)) return undefined;
    seen.add(key);
    if (mod.decls.has(expr.text)) {
      const node = mod.decls.get(expr.text);
      if (node?.kind === K.Identifier) return resolveLocalDecl(mod, node, seen);
      return { mod, name: expr.text, node };
    }
    const imp = mod.imports.get(expr.text);
    if (imp) {
      const file = localFile(mod, imp[0]);
      const next = file ? moduleFor(file) : undefined;
      if (next) return resolveExportDecl(next, imp[1], seen);
    }
    return undefined;
  }

  function resolveConstExpr(mod, expr, localVars, seen = new Set()) {
    expr = unwrap(expr);
    if (!expr) return undefined;
    if (expr.kind === K.Identifier) {
      const key = mod.file + "@var:" + expr.text;
      if (seen.has(key)) return undefined;
      const nextSeen = new Set(seen).add(key);
      if (localVars?.has(expr.text)) {
        return { mod, expr: localVars.get(expr.text), seen: nextSeen };
      }
      if (mod.vars.has(expr.text)) {
        return { mod, expr: mod.vars.get(expr.text), seen: nextSeen };
      }
      const resolved = resolveLocalDecl(mod, expr);
      if (resolved) return { mod: resolved.mod, expr: resolved.node, seen: nextSeen };
      return undefined;
    }
    if (expr.kind === K.PropertyAccessExpression) {
      const owner = resolveConstExpr(mod, expr.expression, localVars, seen);
      if (!owner) return undefined;
      const prop = member(owner.expr, expr.name.text);
      if (prop) return { mod: owner.mod, expr: prop, seen: owner.seen };
    }
    return undefined;
  }

  return {
    K,
    unwrap,
    unwrapComponent,
    string,
    member,
    localFile,
    moduleFor,
    resolveExternal,
    resolveExportDecl,
    resolveLocalDecl,
    resolveConstExpr,
  };
}

function discoverExpo(root, app, appFiles, graph, report) {
  const { K, moduleFor, resolveExportDecl } = graph;
  const variants = new Map();
  for (const file of appFiles) {
    const stem = slash(relative(app, file)).slice(0, -extname(file).length);
    const platform = /\.(android|ios|native|web)$/.exec(stem);
    const key = platform ? stem.slice(0, platform.index) : stem;
    const leaf = key.split("/").at(-1);
    if (
      leaf === "_layout" ||
      leaf.endsWith("+api") ||
      (leaf.startsWith("+") && leaf !== "+not-found")
    )
      continue;
    if (!variants.has(key)) variants.set(key, new Map());
    variants.get(key).set(platform?.[1] ?? "base", file);
  }
  const entries = [];
  for (const [key, filesByVariant] of variants) {
    const base = filesByVariant.get("base");
    if (!base) {
      if ([...filesByVariant.keys()].some((v) => v !== "web")) {
        report.warn("Expo Router requires a non-platform route file for " + key);
      }
      continue;
    }
    const mod = moduleFor(base);
    const sf = mod?.sf;
    const decl = sf?.statements.find(
      (s) =>
        ([K.FunctionDeclaration, K.ClassDeclaration].includes(s.kind) &&
          s.modifiers?.some((m) => m.kind === K.DefaultKeyword)) ||
        (s.kind === K.ExportAssignment && !s.isExportEquals) ||
        (s.kind === K.ExportDeclaration &&
          !s.isTypeOnly &&
          s.exportClause?.elements?.some((e) => !e.isTypeOnly && e.name.text === "default")),
    );
    if (!decl) {
      report.warn("No parseable default screen export in " + slash(relative(root, base)));
      continue;
    }
    const parts = key.split("/");
    if (parts.at(-1) === "index") parts.pop();
    let names = [""];
    for (const segment of parts) {
      const group = /^\(([^()]+,[^()]+)\)$/.exec(segment);
      const segments = group ? group[1].split(",").map((s) => "(" + s.trim() + ")") : [segment];
      names = names.flatMap((prefix) => segments.map((s) => prefix + "/" + s));
    }
    const path = "/" + parts.filter((p) => !/^\(.+\)$/.test(p)).join("/");
    const rootDecl = resolveExportDecl(mod, "default");
    for (const name of names) {
      const screen = {
        name: name || "/",
        path,
        source: slash(relative(root, base)),
        line: lineOf(sf, decl),
        ...(path.includes("[") ? { dynamic: true } : {}),
      };
      report.screens.push(screen);
      entries.push({ screen, rootDecl, navigator: null });
    }
  }
  extractExpoEdges(entries, graph, report);
}

const EXPO_ROUTER_METHODS = new Set(["push", "replace", "navigate", "dismissTo"]);

function normalizePathText(raw, currentPath) {
  let clean = raw.split(/[?#]/, 1)[0];
  if (!clean) return "/";
  if (clean.startsWith("./") || clean.startsWith("../")) {
    const baseParts = (currentPath || "/")
      .split("/")
      .filter((s) => s.length > 0 && !/^\(.+\)$/.test(s));
    const dir = baseParts.slice(0, -1);
    for (const part of clean.split("/")) {
      if (!part || part === ".") continue;
      if (part === "..") dir.pop();
      else dir.push(part);
    }
    clean = "/" + dir.join("/");
  }
  if (!clean.startsWith("/")) return undefined;
  const parts = clean.split("/").filter(Boolean);
  return "/" + parts.join("/");
}

function splitPathSegments(path) {
  return path.split("/").filter(Boolean);
}

function matchExpoTarget(pattern, screens, currentPath) {
  if (pattern.exact) {
    const normalized = normalizePathText(pattern.raw, currentPath);
    if (!normalized) return [];
    const byName = screens.filter((s) => s.name === normalized);
    if (byName.length > 0) return byName;
    const byExact = screens.filter((s) => s.path === normalized);
    if (byExact.length > 0) return byExact;
    const segs = splitPathSegments(normalized);
    return screens.filter((s) => {
      const routeSegs = splitPathSegments(s.path);
      if (routeSegs.length !== segs.length) return false;
      return routeSegs.every((rs, i) => {
        if (/^\[\.\.\..+\]$/.test(rs)) return false;
        if (/^\[.+\]$/.test(rs)) return true;
        return rs === segs[i];
      });
    });
  }
  const segs = pattern.segments;
  if (!segs.length || !segs.some((s) => !s.dynamic)) return [];
  return screens.filter((s) => {
    const routeSegs = splitPathSegments(s.path);
    if (routeSegs.length !== segs.length) return false;
    return routeSegs.every((rs, i) => {
      if (/^\[\.\.\..+\]$/.test(rs)) return false;
      const seg = segs[i];
      if (seg.dynamic) return /^\[.+\]$/.test(rs);
      return rs === seg.text;
    });
  });
}

function evalPathTargets(graph, mod, expr, conditions, localVars, seen = new Set()) {
  const { K, unwrap, string, member, resolveConstExpr } = graph;
  expr = unwrap(expr);
  if (!expr) return [{ kind: "dynamic", text: "<empty>", conditions }];
  const exprText = collapseText(expr.getText(mod.sf));

  if (expr.kind === K.ConditionalExpression) {
    const test = collapseText(expr.condition.getText(mod.sf), 80);
    return [
      ...evalPathTargets(graph, mod, expr.whenTrue, [...conditions, test], localVars, seen),
      ...evalPathTargets(
        graph,
        mod,
        expr.whenFalse,
        [...conditions, "!(" + test + ")"],
        localVars,
        seen,
      ),
    ];
  }
  if (expr.kind === K.ObjectLiteralExpression) {
    const pathname = member(expr, "pathname");
    if (!pathname) return [{ kind: "dynamic", text: exprText, conditions }];
    return evalPathTargets(graph, mod, pathname, conditions, localVars, seen);
  }
  const lit = string(expr);
  if (lit !== undefined) {
    if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(lit)) {
      return [{ kind: "external", url: lit, conditions }];
    }
    return [{ kind: "pattern", exact: true, raw: lit, conditions }];
  }
  if (expr.kind === K.TemplateExpression) {
    const DYN = "\0DYN\0";
    let built = expr.head.text;
    let hasDynamic = false;
    for (const span of expr.templateSpans) {
      const sub = evalLiteralString(graph, mod, span.expression, localVars, seen);
      if (sub !== undefined) {
        built += sub;
      } else {
        built += DYN;
        hasDynamic = true;
      }
      built += span.literal.text;
    }
    if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(built)) {
      return [{ kind: "external", url: built, conditions }];
    }
    const pathPart = built.split(/[?#]/, 1)[0];
    if (!hasDynamic) {
      return [{ kind: "pattern", exact: true, raw: pathPart, conditions }];
    }
    if (!pathPart.startsWith("/")) {
      return [{ kind: "dynamic", text: exprText, conditions }];
    }
    const rawSegs = pathPart.split("/").filter(Boolean);
    const segments = [];
    for (const seg of rawSegs) {
      if (seg === DYN) {
        segments.push({ dynamic: true, text: "*" });
      } else if (seg.includes(DYN)) {
        return [{ kind: "dynamic", text: exprText, conditions }];
      } else {
        segments.push({ dynamic: false, text: seg });
      }
    }
    if (!segments.some((s) => !s.dynamic)) {
      return [{ kind: "dynamic", text: exprText, conditions }];
    }
    const display = "/" + segments.map((s) => (s.dynamic ? ":param" : s.text)).join("/");
    return [{ kind: "pattern", exact: false, raw: display, segments, conditions }];
  }
  if (expr.kind === K.BinaryExpression && expr.operatorToken.kind === K.PlusToken) {
    const litJoin = evalLiteralString(graph, mod, expr, localVars, seen);
    if (litJoin !== undefined) {
      if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(litJoin)) {
        return [{ kind: "external", url: litJoin, conditions }];
      }
      return [{ kind: "pattern", exact: true, raw: litJoin, conditions }];
    }
    return [{ kind: "dynamic", text: exprText, conditions }];
  }
  if (expr.kind === K.Identifier || expr.kind === K.PropertyAccessExpression) {
    const resolved = resolveConstExpr(mod, expr, localVars, seen);
    if (resolved) {
      return evalPathTargets(graph, resolved.mod, resolved.expr, conditions, undefined, resolved.seen);
    }
  }
  return [{ kind: "dynamic", text: exprText, conditions }];
}

function evalLiteralString(graph, mod, expr, localVars, seen = new Set()) {
  const { K, unwrap, string, resolveConstExpr } = graph;
  expr = unwrap(expr);
  if (!expr) return undefined;
  const direct = string(expr);
  if (direct !== undefined) return direct;
  if (expr.kind === K.TemplateExpression) {
    let out = expr.head.text;
    for (const span of expr.templateSpans) {
      const part = evalLiteralString(graph, mod, span.expression, localVars, seen);
      if (part === undefined) return undefined;
      out += part + span.literal.text;
    }
    return out;
  }
  if (expr.kind === K.BinaryExpression && expr.operatorToken.kind === K.PlusToken) {
    const left = evalLiteralString(graph, mod, expr.left, localVars, seen);
    const right = evalLiteralString(graph, mod, expr.right, localVars, seen);
    if (left !== undefined && right !== undefined) return left + right;
    return undefined;
  }
  if (expr.kind === K.Identifier || expr.kind === K.PropertyAccessExpression) {
    const resolved = resolveConstExpr(mod, expr, localVars, seen);
    if (resolved) {
      return evalLiteralString(graph, resolved.mod, resolved.expr, undefined, resolved.seen);
    }
  }
  return undefined;
}

function evalNameTargets(graph, mod, expr, conditions, localVars, seen = new Set()) {
  const { K, unwrap, resolveConstExpr } = graph;
  expr = unwrap(expr);
  if (!expr) return [{ kind: "dynamic", text: "<empty>", conditions }];
  const exprText = collapseText(expr.getText(mod.sf));
  if (expr.kind === K.ConditionalExpression) {
    const test = collapseText(expr.condition.getText(mod.sf), 80);
    return [
      ...evalNameTargets(graph, mod, expr.whenTrue, [...conditions, test], localVars, seen),
      ...evalNameTargets(
        graph,
        mod,
        expr.whenFalse,
        [...conditions, "!(" + test + ")"],
        localVars,
        seen,
      ),
    ];
  }
  const lit = evalLiteralString(graph, mod, expr, localVars, seen);
  if (lit !== undefined) return [{ kind: "literal", value: lit, conditions }];
  if (expr.kind === K.Identifier || expr.kind === K.PropertyAccessExpression) {
    const resolved = resolveConstExpr(mod, expr, localVars, seen);
    if (resolved) {
      return evalNameTargets(graph, resolved.mod, resolved.expr, conditions, undefined, resolved.seen);
    }
  }
  return [{ kind: "dynamic", text: exprText, conditions }];
}

function extractParamProps(K, fnNode) {
  const first = fnNode?.parameters?.[0]?.name;
  const propAliases = new Map();
  let propsObj;
  if (first?.kind === K.Identifier) {
    propsObj = first.text;
  } else if (first?.kind === K.ObjectBindingPattern) {
    for (const el of first.elements) {
      if (el.name.kind === K.Identifier) {
        const key = (el.propertyName ?? el.name)?.text;
        if (key) propAliases.set(el.name.text, key);
      }
    }
  }
  return { propsObj, propAliases };
}

function readJsxStaticProps(graph, mod, el, localVars) {
  const { K, unwrap } = graph;
  const map = new Map();
  for (const attr of el.attributes?.properties ?? []) {
    if (attr.kind !== K.JsxAttribute || !attr.name?.text) continue;
    const key = attr.name.text;
    if (!attr.initializer) {
      map.set(key, true);
      continue;
    }
    const raw = attr.initializer.kind === K.JsxExpression ? attr.initializer.expression : attr.initializer;
    const expr = unwrap(raw);
    if (!expr) continue;
    if (expr.kind === K.TrueKeyword) map.set(key, true);
    else if (expr.kind === K.FalseKeyword) map.set(key, false);
    else {
      const str = evalLiteralString(graph, mod, expr, localVars);
      if (str !== undefined) map.set(key, str);
    }
  }
  return map;
}

function lookupStaticProp(K, unwrap, expr, paramInfo, staticProps) {
  if (!staticProps || !staticProps.size) return undefined;
  expr = unwrap(expr);
  if (!expr) return undefined;
  if (expr.kind === K.Identifier && paramInfo.propAliases.has(expr.text)) {
    const key = paramInfo.propAliases.get(expr.text);
    return staticProps.has(key) ? staticProps.get(key) : undefined;
  }
  if (
    expr.kind === K.PropertyAccessExpression &&
    paramInfo.propsObj &&
    expr.expression?.kind === K.Identifier &&
    expr.expression.text === paramInfo.propsObj &&
    staticProps.has(expr.name.text)
  ) {
    return staticProps.get(expr.name.text);
  }
  return undefined;
}

function evalStaticValue(graph, mod, expr, paramInfo, staticProps, localVars) {
  const { K, unwrap } = graph;
  expr = unwrap(expr);
  if (!expr) return undefined;
  if (expr.kind === K.TrueKeyword) return true;
  if (expr.kind === K.FalseKeyword) return false;
  const prop = lookupStaticProp(K, unwrap, expr, paramInfo, staticProps);
  if (prop !== undefined) return prop;
  return evalLiteralString(graph, mod, expr, localVars);
}

function evalStaticCondition(graph, mod, expr, paramInfo, staticProps, localVars) {
  if (!staticProps || !staticProps.size) return undefined;
  const { K, unwrap } = graph;
  expr = unwrap(expr);
  if (!expr) return undefined;
  if (expr.kind === K.PrefixUnaryExpression && expr.operator === K.ExclamationToken) {
    const inner = evalStaticCondition(graph, mod, expr.operand, paramInfo, staticProps, localVars);
    return inner === undefined ? undefined : !inner;
  }
  if (expr.kind === K.BinaryExpression) {
    const op = expr.operatorToken.kind;
    if (
      op === K.EqualsEqualsEqualsToken ||
      op === K.EqualsEqualsToken ||
      op === K.ExclamationEqualsEqualsToken ||
      op === K.ExclamationEqualsToken
    ) {
      const left = evalStaticValue(graph, mod, expr.left, paramInfo, staticProps, localVars);
      const right = evalStaticValue(graph, mod, expr.right, paramInfo, staticProps, localVars);
      if (left !== undefined && right !== undefined) {
        const eq = left === right;
        return op === K.EqualsEqualsEqualsToken || op === K.EqualsEqualsToken ? eq : !eq;
      }
      return undefined;
    }
    if (op === K.AmpersandAmpersandToken) {
      const left = evalStaticCondition(graph, mod, expr.left, paramInfo, staticProps, localVars);
      const right = evalStaticCondition(graph, mod, expr.right, paramInfo, staticProps, localVars);
      if (left === false || right === false) return false;
      if (left === true && right === true) return true;
      return undefined;
    }
    if (op === K.BarBarToken) {
      const left = evalStaticCondition(graph, mod, expr.left, paramInfo, staticProps, localVars);
      const right = evalStaticCondition(graph, mod, expr.right, paramInfo, staticProps, localVars);
      if (left === true || right === true) return true;
      if (left === false && right === false) return false;
      return undefined;
    }
  }
  const prop = lookupStaticProp(K, unwrap, expr, paramInfo, staticProps);
  if (typeof prop === "boolean") return prop;
  if (typeof prop === "string") return prop.length > 0;
  return undefined;
}

function staticPropsKey(staticProps) {
  if (!staticProps || !staticProps.size) return "";
  return [...staticProps.entries()]
    .sort((a, b) => compare(a[0], b[0]))
    .map(([k, v]) => `${k}=${JSON.stringify(v)}`)
    .join("&");
}

function collectFunctionLocals(graph, fnNode) {
  const { K, unwrap } = graph;
  const localVars = new Map();
  const body = fnNode?.body;
  if (!body || body.kind !== K.Block) return localVars;
  for (const stmt of body.statements) {
    if (stmt.kind === K.VariableStatement && stmt.declarationList) {
      for (const d of stmt.declarationList.declarations) {
        if (d.name.kind === K.Identifier && d.initializer) {
          localVars.set(d.name.text, unwrap(d.initializer));
        }
      }
    }
  }
  return localVars;
}

function extractReturnExpressions(K, node) {
  const results = [];
  if (!node) return results;
  if (node.kind === K.ArrowFunction && node.body && node.body.kind !== K.Block) {
    results.push(node.body);
    return results;
  }
  const body = node.body;
  if (!body || body.kind !== K.Block) return results;
  function scan(n) {
    if (
      n !== body &&
      (n.kind === K.ArrowFunction ||
        n.kind === K.FunctionExpression ||
        n.kind === K.FunctionDeclaration)
    )
      return;
    if (n.kind === K.ReturnStatement && n.expression) results.push(n.expression);
    n.forEachChild(scan);
  }
  scan(body);
  return results;
}

function extractExpoEdges(entries, graph, report) {
  const { K, unwrap, resolveExternal, resolveLocalDecl } = graph;
  const allScreens = entries.map((e) => e.screen);
  const hookRouterInfo = new Map();

  function isExpoImport(mod, expr, name) {
    const ext = resolveExternal(mod, expr);
    return ext?.[0] === "expo-router" && ext[1] === name;
  }

  function analyzeExpoRouterReturn(mod, fnNode, seen = new Set()) {
    if (!fnNode) return { returnsRouter: false, routerProps: new Set() };
    const key = mod.file + "@" + fnNode.pos;
    if (hookRouterInfo.has(key)) return hookRouterInfo.get(key);
    if (seen.has(key)) return { returnsRouter: false, routerProps: new Set() };
    seen.add(key);

    const { routerBindings } = collectExpoBindings(mod, fnNode, seen);
    const routerProps = new Set();
    let returnsRouter = false;
    for (const rawRet of extractReturnExpressions(K, fnNode)) {
      const ret = unwrap(rawRet);
      if (!ret) continue;
      if (ret.kind === K.Identifier && routerBindings.has(ret.text)) {
        returnsRouter = true;
      } else if (ret.kind === K.CallExpression && isUseRouterCall(mod, ret, seen)) {
        returnsRouter = true;
      } else if (ret.kind === K.ObjectLiteralExpression) {
        for (const prop of ret.properties) {
          if (prop.kind === K.ShorthandPropertyAssignment && routerBindings.has(prop.name.text)) {
            routerProps.add(prop.name.text);
          } else if (prop.kind === K.PropertyAssignment && prop.name?.text) {
            const val = unwrap(prop.initializer);
            if (
              (val?.kind === K.Identifier && routerBindings.has(val.text)) ||
              (val?.kind === K.CallExpression && isUseRouterCall(mod, val, seen))
            ) {
              routerProps.add(prop.name.text);
            }
          }
        }
      }
    }
    const info = { returnsRouter, routerProps };
    hookRouterInfo.set(key, info);
    return info;
  }

  function isUseRouterCall(mod, callExpr, seen = new Set()) {
    if (isExpoImport(mod, callExpr.expression, "useRouter")) return true;
    const decl = resolveLocalDecl(mod, callExpr.expression);
    if (!decl) return false;
    return analyzeExpoRouterReturn(decl.mod, decl.node, seen).returnsRouter;
  }

  function collectExpoBindings(mod, fnNode, seen = new Set()) {
    const routerBindings = new Set();
    const routerPropObjects = new Map();
    for (const [localName, [spec, imported]] of mod.imports) {
      if (spec === "expo-router" && imported === "router") routerBindings.add(localName);
    }
    walk(fnNode, (node) => {
      if (node.kind !== K.VariableDeclaration || !node.initializer) return;
      const init = unwrap(node.initializer);
      if (!init) return;
      if (node.name.kind === K.Identifier) {
        if (init.kind === K.CallExpression) {
          if (isUseRouterCall(mod, init, seen)) {
            routerBindings.add(node.name.text);
            return;
          }
          const decl = resolveLocalDecl(mod, init.expression);
          if (decl) {
            const info = analyzeExpoRouterReturn(decl.mod, decl.node, seen);
            if (info.returnsRouter) routerBindings.add(node.name.text);
            if (info.routerProps.size > 0) routerPropObjects.set(node.name.text, info.routerProps);
          }
        } else if (init.kind === K.Identifier && routerBindings.has(init.text)) {
          routerBindings.add(node.name.text);
        } else if (
          init.kind === K.PropertyAccessExpression &&
          init.expression?.kind === K.Identifier &&
          routerPropObjects.get(init.expression.text)?.has(init.name.text)
        ) {
          routerBindings.add(node.name.text);
        }
      } else if (node.name.kind === K.ObjectBindingPattern) {
        let props;
        if (init.kind === K.Identifier) props = routerPropObjects.get(init.text);
        else if (init.kind === K.CallExpression) {
          const decl = resolveLocalDecl(mod, init.expression);
          if (decl) props = analyzeExpoRouterReturn(decl.mod, decl.node, seen).routerProps;
        }
        if (props?.size) {
          for (const el of node.name.elements) {
            const propName = (el.propertyName ?? el.name)?.text;
            if (propName && props.has(propName) && el.name.kind === K.Identifier) {
              routerBindings.add(el.name.text);
            }
          }
        }
      }
    });
    return { routerBindings, routerPropObjects };
  }

  for (const entry of entries) {
    if (!entry.rootDecl) continue;
    const from = screenRef(entry.screen);
    const visited = new Set();
    const queue = [{ ...entry.rootDecl, via: [], staticProps: undefined }];

    for (let qi = 0; qi < queue.length; qi++) {
      const current = queue[qi];
      const visitKey =
        current.mod.file +
        "#" +
        current.name +
        "@" +
        current.node.pos +
        "?" +
        staticPropsKey(current.staticProps);
      if (visited.has(visitKey)) continue;
      visited.add(visitKey);

      const { mod, node: fnNode, via, staticProps } = current;
      const { sf } = mod;
      const localVars = collectFunctionLocals(graph, fnNode);
      const paramInfo = extractParamProps(K, fnNode);
      const { routerBindings, routerPropObjects } = collectExpoBindings(mod, fnNode);

      function recordTarget(callNode, kind, targetExpr, conds) {
        const callText = collapseText(callNode.getText(sf));
        const line = lineOf(sf, callNode);
        const propVal = lookupStaticProp(K, unwrap, targetExpr, paramInfo, staticProps);
        const results =
          typeof propVal === "string"
            ? /^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(propVal)
              ? [{ kind: "external", url: propVal, conditions: conds }]
              : [{ kind: "pattern", exact: true, raw: propVal, conditions: conds }]
            : evalPathTargets(graph, mod, targetExpr, conds, localVars);
        for (const res of results) {
          const condition = res.conditions.length ? res.conditions.join(" && ") : undefined;
          if (res.kind === "external") continue;
          if (res.kind === "dynamic") {
            report.unresolvedEdges.push({
              from,
              navigationKind: kind,
              source: mod.source,
              line,
              call: callText,
              reason: "dynamic-target",
              detail: `Navigation target \`${res.text}\` cannot be statically resolved.`,
              ...(condition ? { condition } : {}),
              ...(via.length ? { via } : {}),
            });
            continue;
          }
          const matches = matchExpoTarget(res, allScreens, entry.screen.path);
          if (matches.length === 1) {
            report.edges.push({
              from,
              to: screenRef(matches[0]),
              navigationKind: kind,
              source: mod.source,
              line,
              call: callText,
              target: matches[0].path,
              ...(condition ? { condition } : {}),
              ...(via.length ? { via } : {}),
            });
          } else if (matches.length === 0) {
            report.unresolvedEdges.push({
              from,
              navigationKind: kind,
              source: mod.source,
              line,
              call: callText,
              target: res.raw,
              reason: "unknown-target",
              detail: `Route \`${res.raw}\` does not match any declared screen.`,
              ...(condition ? { condition } : {}),
              ...(via.length ? { via } : {}),
            });
          } else {
            report.unresolvedEdges.push({
              from,
              navigationKind: kind,
              source: mod.source,
              line,
              call: callText,
              target: res.raw,
              reason: "ambiguous-target",
              detail: `Route \`${res.raw}\` matches ${matches.length} declared screens.`,
              candidates: matches.map(screenRef),
              ...(condition ? { condition } : {}),
              ...(via.length ? { via } : {}),
            });
          }
        }
      }

      function scan(node, conds) {
        if (node.kind === K.IfStatement) {
          const decided = evalStaticCondition(graph, mod, node.expression, paramInfo, staticProps, localVars);
          if (decided === true) {
            scan(node.thenStatement, conds);
            return;
          }
          if (decided === false) {
            if (node.elseStatement) scan(node.elseStatement, conds);
            return;
          }
          const test = collapseText(node.expression.getText(sf), 80);
          scan(node.thenStatement, [...conds, test]);
          if (node.elseStatement) scan(node.elseStatement, [...conds, "!(" + test + ")"]);
          return;
        }
        if (node.kind === K.ConditionalExpression) {
          const decided = evalStaticCondition(graph, mod, node.condition, paramInfo, staticProps, localVars);
          if (decided === true) {
            scan(node.whenTrue, conds);
            return;
          }
          if (decided === false) {
            scan(node.whenFalse, conds);
            return;
          }
          const test = collapseText(node.condition.getText(sf), 80);
          scan(node.whenTrue, [...conds, test]);
          scan(node.whenFalse, [...conds, "!(" + test + ")"]);
          return;
        }
        if (
          node.kind === K.BinaryExpression &&
          node.operatorToken.kind === K.AmpersandAmpersandToken
        ) {
          const decided = evalStaticCondition(graph, mod, node.left, paramInfo, staticProps, localVars);
          if (decided === true) {
            scan(node.right, conds);
            return;
          }
          if (decided === false) return;
          scan(node.left, conds);
          scan(node.right, [...conds, collapseText(node.left.getText(sf), 80)]);
          return;
        }

        const el =
          node.kind === K.JsxElement
            ? node.openingElement
            : node.kind === K.JsxSelfClosingElement
              ? node
              : undefined;
        if (el) {
          const tag = el.tagName;
          const isLink = isExpoImport(mod, tag, "Link");
          const isRedirect = isExpoImport(mod, tag, "Redirect");
          if (isLink || isRedirect) {
            const hrefAttr = el.attributes?.properties?.find((p) => p.name?.text === "href");
            if (hrefAttr?.initializer) {
              const targetExpr = hrefAttr.initializer.expression ?? hrefAttr.initializer;
              recordTarget(el, isRedirect ? "redirect" : "link", targetExpr, conds);
            }
          } else if (tag && /^[A-Z]/.test(tag.getText(sf))) {
            const childDecl = resolveLocalDecl(mod, tag);
            if (childDecl && childDecl.node) {
              const childProps = readJsxStaticProps(graph, mod, el, localVars);
              queue.push({ ...childDecl, via: [...via, childDecl.name], staticProps: childProps });
            }
          }
        }

        if (node.kind === K.CallExpression) {
          const callee = unwrap(node.expression);
          if (callee?.kind === K.PropertyAccessExpression && EXPO_ROUTER_METHODS.has(callee.name.text)) {
            const recv = unwrap(callee.expression);
            const isKnownRouter =
              (recv?.kind === K.Identifier && routerBindings.has(recv.text)) ||
              (recv?.kind === K.PropertyAccessExpression &&
                recv.expression?.kind === K.Identifier &&
                routerPropObjects.get(recv.expression.text)?.has(recv.name.text)) ||
              (recv?.kind === K.Identifier && isExpoImport(mod, recv, "router"));
            if (isKnownRouter && node.arguments.length >= 1) {
              recordTarget(node, "navigate", node.arguments[0], conds);
            }
          } else if (callee && (callee.kind === K.Identifier || callee.kind === K.PropertyAccessExpression)) {
            const helper = resolveLocalDecl(mod, callee);
            if (
              helper &&
              helper.node &&
              [K.FunctionDeclaration, K.ArrowFunction, K.FunctionExpression].includes(helper.node.kind)
            ) {
              queue.push({ ...helper, via: [...via, helper.name] });
            }
          }
        }

        node.forEachChild((child) => {
          scan(child, conds);
        });
      }

      scan(fnNode, []);
    }
  }
}

function walk(node, visit) {
  visit(node);
  node.forEachChild((child) => {
    walk(child, visit);
  });
}

const navigatorExport = (module, name) =>
  module.startsWith("@react-navigation/") && /^create[A-Za-z]*Navigator$/.test(name);

const REACT_NAV_PACKAGES = new Set([
  "@react-navigation/native",
  "@react-navigation/core",
  "@react-navigation/routers",
  "@react-navigation/native-stack",
  "@react-navigation/stack",
  "@react-navigation/bottom-tabs",
  "@react-navigation/drawer",
  "@react-navigation/material-top-tabs",
]);

const REACT_NAV_DIRECT_METHODS = new Set(["navigate", "push", "replace", "popTo", "jumpTo"]);

function discoverNavigation(root, files, graph, report) {
  const { K, unwrap, string, member, localFile, moduleFor, resolveLocalDecl } = graph;

  function isFactory(mod, expr) {
    if (mod.factories.has(expr?.text)) return true;
    const ns = mod.namespaces.get(expr?.expression?.text);
    if (ns && navigatorExport(ns, expr.name?.text)) return true;
    let binding = mod.imports.get(expr?.text);
    const seen = new Set();
    while (binding) {
      const [spec, name] = binding;
      if (navigatorExport(spec, name)) return true;
      const file = localFile(mod, spec);
      const key = file + "#" + name;
      if (!file || seen.has(key)) break;
      seen.add(key);
      mod = moduleFor(file);
      if (!mod) break;
      if (mod.factories.has(name)) return true;
      binding = mod.exports.get(name);
    }
    return false;
  }

  const entries = [];

  for (const file of files) {
    // A file re-exporting a factory can also be loaded lazily by moduleFor.
    if (!/Navigator|\.Screen\b|@react-navigation\/|\bscreens\s*:/.test(readFileSync(file, "utf8")))
      continue;
    const mod = moduleFor(file);
    if (!mod) continue;
    const { sf } = mod;
    const source = mod.source;
    const platform = /\.(ios|android)\.[^.]+$/.exec(file)?.[1];
    const scope = platform ? ['Platform.OS === "' + platform + '"'] : [];
    function warnAt(n, message) {
      report.warn(source + ":" + lineOf(sf, n) + " " + message);
    }
    function literal(n, seen = new Set()) {
      n = unwrap(n);
      if (!n || seen.has(n)) return;
      if (n.kind === K.Identifier) return literal(mod.vars.get(n.text), new Set(seen).add(n));
      if (n.kind !== K.TemplateExpression) return string(n);
      let result = n.head.text;
      for (const span of n.templateSpans) {
        const value = literal(span.expression, seen);
        if (value === undefined) return;
        result += value + span.literal.text;
      }
      return result;
    }
    function add(n, name, linking, conditions, componentExpr, navigatorId) {
      const path = linking === undefined ? name : "/" + linking.replace(/^\/+/, "");
      const screen = {
        name,
        path,
        source,
        line: lineOf(sf, n),
        ...(conditions.length ? { condition: conditions.join(" && ") } : {}),
        ...(/(?:^|\/)(?::|\*)/.test(path) ? { dynamic: true } : {}),
      };
      report.screens.push(screen);
      const rootDecl = componentExpr ? resolveLocalDecl(mod, componentExpr) : undefined;
      entries.push({ screen, rootDecl, navigator: navigatorId });
    }
    function entriesOf(input, conditions, accept, seen = new Set()) {
      const n = unwrap(input);
      if (!n) return;
      if (n.kind === K.Identifier && mod.vars.has(n.text) && !seen.has(n)) {
        entriesOf(mod.vars.get(n.text), conditions, accept, new Set(seen).add(n));
      } else if (n.kind === K.ConditionalExpression) {
        const test = n.condition.getText(sf);
        entriesOf(n.whenTrue, [...conditions, test], accept, seen);
        entriesOf(n.whenFalse, [...conditions, "!(" + test + ")"], accept, seen);
      } else if (
        n.kind === K.BinaryExpression &&
        n.operatorToken.kind === K.AmpersandAmpersandToken
      ) {
        entriesOf(n.right, [...conditions, n.left.getText(sf)], accept, seen);
      } else if (n.kind === K.ObjectLiteralExpression) {
        for (const p of n.properties) {
          if (p.kind === K.SpreadAssignment) entriesOf(p.expression, conditions, accept, seen);
          else if (p.name?.text !== undefined) accept(p, conditions);
          else warnAt(p, "Computed registration key could not be resolved");
        }
      } else warnAt(n, "Registration object could not be resolved statically");
    }
    function config(input, navigatorId, conditions = []) {
      entriesOf(input, conditions, (p, branch) => {
        if (p.name.text === "screens") {
          entriesOf(p.initializer ?? p.name, branch, (screenProp, active) => {
            const value = unwrap(screenProp.initializer ?? screenProp.name);
            const body = value?.kind === K.CallExpression ? value.arguments[0] : value;
            const link = member(body, "linking");
            const href = literal(link) ?? literal(member(link, "path"));
            if (link && href === undefined)
              warnAt(link, "Linking path could not be resolved statically");
            const guard = member(body, "if");
            const compExpr =
              member(body, "screen") ??
              (value?.kind === K.Identifier ||
              value?.kind === K.ArrowFunction ||
              value?.kind === K.FunctionExpression
                ? value
                : undefined);
            add(
              screenProp,
              screenProp.name.text,
              href,
              guard ? [...active, guard.getText(sf)] : active,
              compExpr,
              navigatorId,
            );
          });
        } else if (p.name.text === "groups") {
          entriesOf(p.initializer ?? p.name, branch, (group, active) => {
            const guard = member(group.initializer, "if");
            config(group.initializer, navigatorId, guard ? [...active, guard.getText(sf)] : active);
          });
        }
      });
    }
    const owners = new Set();
    walk(sf, (node) => {
      if (node.kind !== K.CallExpression || !isFactory(mod, node.expression)) return;
      const parent = node.parent;
      const navName =
        parent?.kind === K.VariableDeclaration && parent.name?.text
          ? parent.name.text
          : `nav@${lineOf(sf, node)}`;
      if (node.arguments.length) config(node.arguments[0], `${source}#${navName}`, scope);
      if (parent?.kind === K.VariableDeclaration) owners.add(parent.name.text);
    });
    function jsx(node, owner, conditions) {
      if (node.kind === K.IfStatement) {
        const test = node.expression.getText(sf);
        jsx(node.thenStatement, owner, [...conditions, test]);
        if (node.elseStatement) jsx(node.elseStatement, owner, [...conditions, "!(" + test + ")"]);
        return;
      }
      if (node.kind === K.ConditionalExpression) {
        const test = node.condition.getText(sf);
        jsx(node.whenTrue, owner, [...conditions, test]);
        jsx(node.whenFalse, owner, [...conditions, "!(" + test + ")"]);
        return;
      }
      if (
        node.kind === K.BinaryExpression &&
        node.operatorToken.kind === K.AmpersandAmpersandToken
      ) {
        jsx(node.right, owner, [...conditions, node.left.getText(sf)]);
        return;
      }
      const el = node.openingElement ?? (node.kind === K.JsxSelfClosingElement ? node : undefined);
      const tag = el?.tagName;
      if (tag?.name?.text === "Navigator")
        owner = owners.has(tag.expression.text) ? tag.expression.text : undefined;
      if (owner && tag?.expression?.text === owner && tag.name?.text === "Screen") {
        const attr = el.attributes.properties.find((p) => p.name?.text === "name")?.initializer;
        const name = literal(attr?.expression ?? attr);
        if (name !== undefined) {
          const compAttr = el.attributes.properties.find((p) => p.name?.text === "component")
            ?.initializer;
          let compExpr = compAttr?.expression ?? compAttr;
          if (!compExpr && node.kind === K.JsxElement) {
            const childFn = node.children?.find(
              (c) =>
                c.kind === K.JsxExpression &&
                c.expression &&
                [K.ArrowFunction, K.FunctionExpression].includes(unwrap(c.expression)?.kind),
            );
            if (childFn) compExpr = childFn.expression;
          }
          add(el, name, undefined, conditions, compExpr, `${source}#${owner}`);
        } else warnAt(el, "Dynamic screen name could not be resolved");
      }
      node.forEachChild((child) => {
        jsx(child, owner, conditions);
      });
    }
    if (owners.size) jsx(sf, undefined, scope);
  }

  extractReactNavEdges(entries, graph, report);
}

function matchReactNavScreen(targetName, sourceEntry, allEntries) {
  if (sourceEntry.navigator) {
    const sameNav = allEntries
      .filter((e) => e.navigator === sourceEntry.navigator && e.screen.name === targetName)
      .map((e) => e.screen);
    if (sameNav.length > 0) return sameNav;
  }
  return allEntries.filter((e) => e.screen.name === targetName).map((e) => e.screen);
}

function extractReactNavEdges(entries, graph, report) {
  const { K, unwrap, member, resolveExternal, resolveLocalDecl } = graph;
  const hookNavCache = new Map();

  function isNavImport(mod, expr, name) {
    const ext = resolveExternal(mod, expr);
    return ext !== undefined && REACT_NAV_PACKAGES.has(ext[0]) && ext[1] === name;
  }

  function isNavRefDecl(mod, expr, seen = new Set()) {
    const decl = resolveLocalDecl(mod, expr);
    if (!decl?.node) return false;
    const key = decl.mod.file + "@" + decl.node.pos;
    if (seen.has(key)) return false;
    seen.add(key);
    const node = unwrap(decl.node);
    return (
      node?.kind === K.CallExpression &&
      isNavImport(decl.mod, node.expression, "createNavigationContainerRef")
    );
  }

  function returnsNavigation(mod, fnNode, seen = new Set()) {
    if (!fnNode) return false;
    const key = mod.file + "@" + fnNode.pos;
    if (hookNavCache.has(key)) return hookNavCache.get(key);
    if (seen.has(key)) return false;
    seen.add(key);
    let result = false;
    for (const rawRet of extractReturnExpressions(K, fnNode)) {
      const ret = unwrap(rawRet);
      if (ret?.kind === K.CallExpression && isUseNavigationCall(mod, ret, seen)) {
        result = true;
        break;
      }
    }
    hookNavCache.set(key, result);
    return result;
  }

  function isUseNavigationCall(mod, callExpr, seen = new Set()) {
    if (isNavImport(mod, callExpr.expression, "useNavigation")) return true;
    const decl = resolveLocalDecl(mod, callExpr.expression);
    if (!decl) return false;
    return returnsNavigation(decl.mod, decl.node, seen);
  }

  function collectNavBindings(mod, fnNode, isScreenRoot) {
    const navBindings = new Set();
    const propsNavNames = new Set();
    if (isScreenRoot && fnNode.parameters?.length) {
      const firstParam = fnNode.parameters[0]?.name;
      if (firstParam?.kind === K.Identifier) {
        propsNavNames.add(firstParam.text);
      } else if (firstParam?.kind === K.ObjectBindingPattern) {
        for (const el of firstParam.elements) {
          const propName = (el.propertyName ?? el.name)?.text;
          if (propName === "navigation" && el.name.kind === K.Identifier) {
            navBindings.add(el.name.text);
          }
        }
      }
    }
    walk(fnNode, (node) => {
      if (node.kind !== K.VariableDeclaration || !node.initializer) return;
      const init = unwrap(node.initializer);
      if (!init || node.name.kind !== K.Identifier) return;
      if (init.kind === K.CallExpression && isUseNavigationCall(mod, init)) {
        navBindings.add(node.name.text);
      } else if (init.kind === K.Identifier && navBindings.has(init.text)) {
        navBindings.add(node.name.text);
      } else if (
        init.kind === K.PropertyAccessExpression &&
        init.expression?.kind === K.Identifier &&
        propsNavNames.has(init.expression.text) &&
        init.name.text === "navigation"
      ) {
        navBindings.add(node.name.text);
      }
    });
    return { navBindings, propsNavNames };
  }

  for (const entry of entries) {
    if (!entry.rootDecl) continue;
    const from = screenRef(entry.screen);
    const visited = new Set();
    const queue = [{ ...entry.rootDecl, via: [], isScreenRoot: true, staticProps: undefined }];

    for (let qi = 0; qi < queue.length; qi++) {
      const current = queue[qi];
      const visitKey =
        current.mod.file +
        "#" +
        current.name +
        "@" +
        current.node.pos +
        "?" +
        staticPropsKey(current.staticProps);
      if (visited.has(visitKey)) continue;
      visited.add(visitKey);

      const { mod, node: fnNode, via, isScreenRoot, staticProps } = current;
      const { sf } = mod;
      const localVars = collectFunctionLocals(graph, fnNode);
      const paramInfo = extractParamProps(K, fnNode);
      const { navBindings, propsNavNames } = collectNavBindings(mod, fnNode, isScreenRoot);

      function isNavReceiver(expr) {
        expr = unwrap(expr);
        if (!expr) return false;
        if (expr.kind === K.Identifier) {
          return navBindings.has(expr.text) || isNavRefDecl(mod, expr);
        }
        if (
          expr.kind === K.PropertyAccessExpression &&
          expr.expression?.kind === K.Identifier &&
          propsNavNames.has(expr.expression.text) &&
          expr.name.text === "navigation"
        ) {
          return true;
        }
        return false;
      }

      function recordNameTarget(callNode, kind, targetExpr, conds, dynamicReason = "dynamic-target") {
        const callText = collapseText(callNode.getText(sf));
        const line = lineOf(sf, callNode);
        const propVal = lookupStaticProp(K, unwrap, targetExpr, paramInfo, staticProps);
        const results =
          typeof propVal === "string"
            ? [{ kind: "literal", value: propVal, conditions: conds }]
            : evalNameTargets(graph, mod, targetExpr, conds, localVars);
        for (const res of results) {
          const condition = res.conditions.length ? res.conditions.join(" && ") : undefined;
          if (res.kind === "dynamic") {
            report.unresolvedEdges.push({
              from,
              navigationKind: kind,
              source: mod.source,
              line,
              call: callText,
              reason: dynamicReason,
              detail: `Navigation target \`${res.text}\` cannot be statically resolved.`,
              ...(condition ? { condition } : {}),
              ...(via.length ? { via } : {}),
            });
            continue;
          }
          const matches = matchReactNavScreen(res.value, entry, entries);
          if (matches.length === 1) {
            report.edges.push({
              from,
              to: screenRef(matches[0]),
              navigationKind: kind,
              source: mod.source,
              line,
              call: callText,
              target: matches[0].name,
              ...(condition ? { condition } : {}),
              ...(via.length ? { via } : {}),
            });
          } else if (matches.length === 0) {
            report.unresolvedEdges.push({
              from,
              navigationKind: kind,
              source: mod.source,
              line,
              call: callText,
              target: res.value,
              reason: "unknown-target",
              detail: `Screen \`${res.value}\` does not match any declared screen.`,
              ...(condition ? { condition } : {}),
              ...(via.length ? { via } : {}),
            });
          } else {
            report.unresolvedEdges.push({
              from,
              navigationKind: kind,
              source: mod.source,
              line,
              call: callText,
              target: res.value,
              reason: "ambiguous-target",
              detail: `Screen \`${res.value}\` matches ${matches.length} declared screens.`,
              candidates: matches.map(screenRef),
              ...(condition ? { condition } : {}),
              ...(via.length ? { via } : {}),
            });
          }
        }
      }

      function recordResetRoutes(callNode, configExpr, conds) {
        const obj = unwrap(configExpr);
        const routes = unwrap(member(obj, "routes"));
        if (routes?.kind === K.ArrayLiteralExpression && routes.elements.length > 0) {
          const last = unwrap(routes.elements.at(-1));
          const nameExpr = member(last, "name");
          if (nameExpr) {
            recordNameTarget(callNode, "navigate", nameExpr, conds);
            return;
          }
        }
        const condition = conds.length ? conds.join(" && ") : undefined;
        report.unresolvedEdges.push({
          from,
          navigationKind: "navigate",
          source: mod.source,
          line: lineOf(sf, callNode),
          call: collapseText(callNode.getText(sf)),
          reason: "dynamic-target",
          detail: "Reset route list cannot be statically resolved.",
          ...(condition ? { condition } : {}),
          ...(via.length ? { via } : {}),
        });
      }

      function handleDispatchAction(callNode, actionExpr, conds) {
        const action = unwrap(actionExpr);
        if (action?.kind === K.CallExpression) {
          const callee = unwrap(action.expression);
          if (callee?.kind === K.PropertyAccessExpression) {
            const method = callee.name.text;
            const isStack = isNavImport(mod, callee.expression, "StackActions");
            const isCommon = isNavImport(mod, callee.expression, "CommonActions");
            const isTab = isNavImport(mod, callee.expression, "TabActions");
            const isDrawer = isNavImport(mod, callee.expression, "DrawerActions");
            if (isStack && ["push", "replace", "popTo"].includes(method) && action.arguments.length >= 1) {
              recordNameTarget(callNode, "navigate", action.arguments[0], conds);
              return;
            }
            if (isCommon && method === "navigate" && action.arguments.length >= 1) {
              const arg = unwrap(action.arguments[0]);
              const target =
                arg?.kind === K.ObjectLiteralExpression ? member(arg, "name") ?? arg : arg;
              recordNameTarget(callNode, "navigate", target, conds);
              return;
            }
            if ((isTab || isDrawer) && method === "jumpTo" && action.arguments.length >= 1) {
              recordNameTarget(callNode, "navigate", action.arguments[0], conds);
              return;
            }
            if (isCommon && method === "reset" && action.arguments.length >= 1) {
              recordResetRoutes(callNode, action.arguments[0], conds);
              return;
            }
            if (
              (isStack && ["pop", "popToTop"].includes(method)) ||
              (isCommon && ["goBack", "setParams"].includes(method)) ||
              (isDrawer && ["openDrawer", "closeDrawer", "toggleDrawer"].includes(method))
            ) {
              return;
            }
          }
        }
        const condition = conds.length ? conds.join(" && ") : undefined;
        report.unresolvedEdges.push({
          from,
          navigationKind: "navigate",
          source: mod.source,
          line: lineOf(sf, callNode),
          call: collapseText(callNode.getText(sf)),
          reason: "dynamic-action",
          detail: `Dispatched navigation action \`${collapseText(actionExpr.getText(sf), 80)}\` cannot be statically resolved.`,
          ...(condition ? { condition } : {}),
          ...(via.length ? { via } : {}),
        });
      }

      function scan(node, conds) {
        if (node.kind === K.IfStatement) {
          const decided = evalStaticCondition(graph, mod, node.expression, paramInfo, staticProps, localVars);
          if (decided === true) {
            scan(node.thenStatement, conds);
            return;
          }
          if (decided === false) {
            if (node.elseStatement) scan(node.elseStatement, conds);
            return;
          }
          const test = collapseText(node.expression.getText(sf), 80);
          scan(node.thenStatement, [...conds, test]);
          if (node.elseStatement) scan(node.elseStatement, [...conds, "!(" + test + ")"]);
          return;
        }
        if (node.kind === K.ConditionalExpression) {
          const decided = evalStaticCondition(graph, mod, node.condition, paramInfo, staticProps, localVars);
          if (decided === true) {
            scan(node.whenTrue, conds);
            return;
          }
          if (decided === false) {
            scan(node.whenFalse, conds);
            return;
          }
          const test = collapseText(node.condition.getText(sf), 80);
          scan(node.whenTrue, [...conds, test]);
          scan(node.whenFalse, [...conds, "!(" + test + ")"]);
          return;
        }
        if (
          node.kind === K.BinaryExpression &&
          node.operatorToken.kind === K.AmpersandAmpersandToken
        ) {
          const decided = evalStaticCondition(graph, mod, node.left, paramInfo, staticProps, localVars);
          if (decided === true) {
            scan(node.right, conds);
            return;
          }
          if (decided === false) return;
          scan(node.left, conds);
          scan(node.right, [...conds, collapseText(node.left.getText(sf), 80)]);
          return;
        }

        const el =
          node.kind === K.JsxElement
            ? node.openingElement
            : node.kind === K.JsxSelfClosingElement
              ? node
              : undefined;
        if (el) {
          const tag = el.tagName;
          if (tag?.name?.text === "Navigator") return;
          if (isNavImport(mod, tag, "Link")) {
            const screenAttr = el.attributes?.properties?.find((p) => p.name?.text === "screen");
            if (screenAttr?.initializer) {
              const targetExpr = screenAttr.initializer.expression ?? screenAttr.initializer;
              recordNameTarget(el, "link", targetExpr, conds);
            }
          } else if (tag && /^[A-Z]/.test(tag.getText(sf))) {
            const childDecl = resolveLocalDecl(mod, tag);
            if (childDecl && childDecl.node) {
              const childProps = readJsxStaticProps(graph, mod, el, localVars);
              queue.push({
                ...childDecl,
                via: [...via, childDecl.name],
                isScreenRoot: false,
                staticProps: childProps,
              });
            }
          }
        }

        if (node.kind === K.CallExpression) {
          const callee = unwrap(node.expression);
          if (callee?.kind === K.PropertyAccessExpression && isNavReceiver(callee.expression)) {
            const method = callee.name.text;
            if (REACT_NAV_DIRECT_METHODS.has(method) && node.arguments.length >= 1) {
              const arg = unwrap(node.arguments[0]);
              const target =
                arg?.kind === K.ObjectLiteralExpression ? member(arg, "name") ?? arg : arg;
              recordNameTarget(node, "navigate", target, conds);
            } else if (method === "reset" && node.arguments.length >= 1) {
              recordResetRoutes(node, node.arguments[0], conds);
            } else if (method === "dispatch" && node.arguments.length >= 1) {
              handleDispatchAction(node, node.arguments[0], conds);
            }
          } else if (callee && (callee.kind === K.Identifier || callee.kind === K.PropertyAccessExpression)) {
            const helper = resolveLocalDecl(mod, callee);
            if (
              helper &&
              helper.node &&
              [K.FunctionDeclaration, K.ArrowFunction, K.FunctionExpression].includes(helper.node.kind)
            ) {
              queue.push({ ...helper, via: [...via, helper.name], isScreenRoot: false });
            }
          }
        }

        node.forEachChild((child) => {
          scan(child, conds);
        });
      }

      scan(fnNode, []);
    }
  }
}

export async function discover(root) {
  root = resolve(root);
  const manifest = JSON.parse(readFileSync(join(root, "package.json"), "utf8"));
  const deps = {
    ...manifest.devDependencies,
    ...manifest.dependencies,
    ...manifest.peerDependencies,
  };
  const expo = Boolean(deps["expo-router"] || manifest.main?.startsWith("expo-router/"));
  const screens = [];
  const edges = [];
  const unresolvedEdges = [];
  const warnings = new Set();
  const report = { screens, edges, unresolvedEdges, warn: (text) => warnings.add(text) };
  const app = expo
    ? [join(root, "src", "app"), join(root, "app")].find(
        (p) => existsSync(p) && statSync(p).isDirectory(),
      )
    : root;
  if (!app) report.warn("No standard Expo Router app directory found");
  else {
    const appFiles = [...sourceFiles(app, expo)].filter((p) => expo || !/\.web\.[^.]+$/.test(p));
    const files = expo ? collectReachableFiles(root, appFiles) : appFiles;
    if (files.length) {
      const parser = await syntax(root, files);
      try {
        const graph = createModuleGraph(root, files, parser, report);
        if (expo) discoverExpo(root, app, appFiles, graph, report);
        else discoverNavigation(root, files, graph, report);
      } finally {
        parser.close();
      }
    }
  }
  if (!screens.length) report.warn("No statically declared native screens found");
  screens.sort(
    (a, b) =>
      compare(a.path, b.path) ||
      compare(a.name, b.name) ||
      compare(a.source, b.source) ||
      a.line - b.line,
  );
  const dedup = (items, keyFn) => {
    const seen = new Set();
    return items.filter((item) => {
      const k = keyFn(item);
      if (seen.has(k)) return false;
      seen.add(k);
      return true;
    });
  };
  const uniqueEdges = dedup(
    edges,
    (e) =>
      `${screenKey(e.from)}\0${screenKey(e.to)}\0${e.source}\0${e.line}\0${e.call}\0${e.condition ?? ""}`,
  ).sort(
    (a, b) =>
      compare(screenKey(a.from), screenKey(b.from)) ||
      compare(screenKey(a.to), screenKey(b.to)) ||
      compare(a.source, b.source) ||
      a.line - b.line ||
      compare(a.call, b.call),
  );
  const uniqueUnresolved = dedup(
    unresolvedEdges,
    (u) =>
      `${u.from ? screenKey(u.from) : ""}\0${u.source}\0${u.line}\0${u.reason}\0${u.call}\0${u.target ?? ""}`,
  ).sort(
    (a, b) =>
      compare(a.source, b.source) ||
      a.line - b.line ||
      compare(a.reason, b.reason) ||
      compare(a.call, b.call),
  );
  return {
    screens,
    edges: uniqueEdges,
    unresolvedEdges: uniqueUnresolved,
    limitations: [...warnings].sort(compare),
  };
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  try {
    console.log(JSON.stringify(await discover(process.argv[2])));
  } catch (error) {
    console.log(
      JSON.stringify({
        screens: [],
        edges: [],
        unresolvedEdges: [],
        limitations: [String(error.message).split("\n")[0]],
      }),
    );
  }
}
