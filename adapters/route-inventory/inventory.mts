// Extract schema-v1 route inventories from framework build evidence. Route tables are
// executed when the framework emits executable configuration; filesystem routes are read
// from the framework-generated manifest rather than re-declared here.
import { createHash } from "node:crypto";
import { existsSync, globSync, mkdtempSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { createRequire } from "node:module";
import { basename, dirname, join, relative, resolve } from "node:path";
import { pathToFileURL } from "node:url";

type Any = any;
type Location = { file: string; line: number; column: number; start: number; end: number };
type Extraction = { model: Any; discovery: Any };

const [rootArg] = process.argv.slice(2);
if (!rootArg) throw new Error("expected a project directory");
const root = resolve(rootArg);
const configPath = join(root, "dui.json");
const profile = existsSync(configPath) ? JSON.parse(readFileSync(configPath, "utf8")) : {};
const app = resolve(root, profile.appRoot ?? ".");
const projectRequire = createRequire(join(app, "package.json"));

function sha256bytes(bytes: Buffer) {
  return createHash("sha256").update(bytes).digest("hex");
}
function lineColumn(text: string, offset: number) {
  const before = text.slice(0, Math.max(0, Math.min(offset, text.length)));
  const lines = before.split(/\r?\n/);
  return { line: lines.length, column: [...lines.at(-1)!].length + 1 };
}
function location(file: string, text: string, start = 0, end = start): Location {
  const at = lineColumn(text, start);
  return {
    file,
    line: at.line,
    column: at.column,
    start: Math.max(0, Math.min(start, text.length)),
    end: Math.max(0, Math.min(end, text.length)),
  };
}
function rel(path: string) {
  return relative(app, path).replaceAll("\\", "/");
}
function normalizeRoute(path: string) {
  let out = path.startsWith("/") ? path : `/${path}`;
  while (out.includes("//")) out = out.replaceAll("//", "/");
  while (out.length > 1 && out.endsWith("/")) out = out.slice(0, -1);
  return out || "/";
}
function joinRoute(parent: string, child: string) {
  if (child.startsWith("/")) return normalizeRoute(child);
  if (!child) return normalizeRoute(parent || "/");
  return normalizeRoute(parent === "/" ? `/${child}` : `${parent}/${child}`);
}
function routeName(path: string) {
  if (path === "/") return "Home";
  const last = path.split("/").filter(Boolean).at(-1) ?? path;
  return last
    .split(/[-_]/)
    .filter(Boolean)
    .map((part) => part[0]?.toUpperCase() + part.slice(1))
    .join(" ");
}

class ModelWriter {
  files = new Map<string, Any>();
  components = new Map<string, Any>();
  screens: Any[] = [];
  diagnostics: Any[] = [];
  unresolved = 0;

  file(path: string, language: string) {
    if (!path || path.startsWith("..") || path.includes("/../")) return undefined;
    const full = join(app, path);
    if (!existsSync(full)) return undefined;
    if (!this.files.has(path)) {
      const bytes = readFileSync(full);
      this.files.set(path, { path, language, sha256: sha256bytes(bytes), imports: [] });
    }
    return path;
  }

  text(path: string) {
    return existsSync(join(app, path)) ? readFileSync(join(app, path), "utf8") : "";
  }

  baseLocation(path: string): Location {
    return location(path, this.text(path), 0, 0);
  }

  component(path: string, exportName: string | undefined, reason: string) {
    const file = this.file(path, path.endsWith(".svelte") ? "svelte" : "typescript");
    if (!file) return undefined;
    const text = this.text(file);
    const name = exportName || basename(file).replace(/\.[^.]+$/, "");
    const id = `${file}#${name}`;
    const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const at =
      text.search(
        new RegExp(`export\\s+(?:default\\s+)?(?:class|function|const)\\s+${escaped}\\b`),
      ) || 0;
    const loc = location(file, text, at < 0 ? 0 : at, at < 0 ? 0 : at);
    if (!this.components.has(id)) {
      this.components.set(id, {
        id,
        name,
        location: loc,
        slots: [],
        root: {
          kind: "placeholder",
          id: `${id}@0`,
          reason,
          subject: "unexpanded component",
          location: loc,
        },
      });
    }
    return { id, location: loc };
  }

  unresolvedComponent(route: string, path: string, reason: string) {
    this.unresolved += 1;
    const file = this.file(path, path.endsWith(".svelte") ? "svelte" : "typescript")
      ? path
      : undefined;
    const source = file ?? path;
    const loc = file
      ? this.baseLocation(file)
      : { file: source, line: 1, column: 1, start: 0, end: 0 };
    const id = `unresolved-route:${route}#route`;
    if (!this.components.has(id)) {
      this.components.set(id, {
        id,
        name: `${route} unresolved route`,
        location: loc,
        slots: [],
        root: {
          kind: "placeholder",
          id: `${id}@0`,
          reason,
          subject: "unresolved route",
          location: loc,
        },
      });
    }
    return { id, location: loc };
  }

  finish(extractor: string) {
    const sort = (rows: Any[], key: string) =>
      rows.sort((a, b) => {
        const left = String(a[key]);
        const right = String(b[key]);
        return left < right ? -1 : left > right ? 1 : 0;
      });
    return {
      schemaVersion: 1,
      extractor: { name: extractor, version: "1" },
      files: sort([...this.files.values()], "path"),
      screens: sort(this.screens, "id"),
      components: sort([...this.components.values()], "id"),
      diagnostics: this.diagnostics,
    };
  }
}

function svelteSourceForNode(index: number) {
  const generated = [
    join(app, ".svelte-kit/generated/build/client/nodes", `${index}.js`),
    join(app, ".svelte-kit/generated/dev/client/nodes", `${index}.js`),
  ];
  for (const file of generated) {
    if (!existsSync(file)) continue;
    const text = readFileSync(file, "utf8");
    const match = text.match(
      /export\s*\{\s*default\s+as\s+component\s*\}\s*from\s*["']([^"']+\.svelte)["']/,
    );
    if (!match) continue;
    const absolute = resolve(dirname(file), match[1]);
    const relativePath = rel(absolute);
    if (existsSync(join(app, relativePath))) return relativePath;
  }
  return undefined;
}

function sveltePath(id: string) {
  const parts = id
    .split("/")
    .filter(Boolean)
    .filter((part) => !/^\(.*\)$/.test(part));
  return normalizeRoute(`/${parts.join("/")}`);
}

async function extractSvelteKit(): Promise<Extraction | undefined> {
  const serverManifest = join(app, ".svelte-kit/output/server/manifest.js");
  const clientApp = join(app, ".svelte-kit/generated/build/client/app.js");
  const pkgPath = join(app, "package.json");
  const pkg = existsSync(pkgPath) ? JSON.parse(readFileSync(pkgPath, "utf8")) : {};
  const usesKit = ["dependencies", "devDependencies", "peerDependencies"].some(
    (key) => pkg[key]?.["@sveltejs/kit"],
  );
  if (!usesKit) return undefined;
  if (!existsSync(serverManifest) && !existsSync(clientApp))
    throw new Error(
      "framework route inventory requires a completed project build: neither .svelte-kit/output/server/manifest.js nor .svelte-kit/generated/build/client/app.js exists",
    );
  const writer = new ModelWriter();
  const rows: { id: string; leaf?: number; layouts: number[] }[] = [];
  let evidence = "";
  if (existsSync(serverManifest)) {
    const imported = await import(pathToFileURL(serverManifest).href);
    const routes = imported.manifest?.routes;
    if (!Array.isArray(routes)) throw new Error("generated server manifest has no route table");
    for (const route of routes) {
      if (!route?.page) continue;
      rows.push({
        id: String(route.id),
        leaf: route.page.leaf,
        layouts: (route.page.layouts ?? []).filter((x: Any) => Number.isInteger(x)),
      });
    }
    evidence = ".svelte-kit/output/server/manifest.js";
  } else {
    const imported = await import(pathToFileURL(clientApp).href);
    const dictionary = imported.dictionary;
    if (!dictionary || typeof dictionary !== "object")
      throw new Error("generated client route dictionary is unavailable");
    for (const [id, entry] of Object.entries(dictionary)) {
      const values = Array.isArray(entry) ? entry : [];
      rows.push({
        id,
        leaf: values[0] as number,
        layouts: (Array.isArray(values[1]) ? values[1] : []).filter((x: Any) =>
          Number.isInteger(x),
        ),
      });
    }
    evidence = ".svelte-kit/generated/build/client/app.js";
  }
  if (!rows.length) throw new Error(`framework-generated route table in ${evidence} has no pages`);
  const missing: string[] = [];
  for (const row of rows) {
    const path = sveltePath(row.id);
    const dynamic = path.includes("[") || path.includes(":") || path.includes("*");
    const leafSource = Number.isInteger(row.leaf) ? svelteSourceForNode(row.leaf!) : undefined;
    const leaf = leafSource
      ? writer.component(
          leafSource,
          undefined,
          "Svelte component expansion is not implemented; this is route inventory evidence",
        )
      : writer.unresolvedComponent(
          path,
          "src/routes/+page.svelte",
          "generated route node does not identify a readable page component",
        );
    if (!leafSource) missing.push(row.id);
    const chain: string[] = [];
    for (const layoutIndex of row.layouts) {
      const source = svelteSourceForNode(layoutIndex);
      if (!source) continue;
      const component = writer.component(
        source,
        undefined,
        "Svelte layout expansion is not implemented; this is route inventory evidence",
      );
      if (component && component.id !== leaf?.id && !chain.includes(component.id))
        chain.push(component.id);
    }
    writer.screens.push({
      id: `route:${path}`,
      name: routeName(path),
      ...(dynamic ? { routeTemplate: path } : { route: path }),
      component: leaf!.id,
      ...(chain.length ? { layoutChain: chain } : {}),
      origin: "syntax",
      location: leaf!.location,
    });
  }
  for (const routeId of missing) {
    writer.diagnostics.push({
      code: "unresolved-route",
      message: `${routeId}: generated route node does not identify a readable page component`,
      location: null,
    });
  }
  return {
    model: writer.finish("dui-route-inventory-sveltekit"),
    discovery: {
      kind: "framework-route-inventory",
      evidence,
      declared: writer.screens.length,
      unresolved: writer.unresolved,
      limitations: [
        "Route inventory comes from the framework-generated build manifest. Component templates are represented as unresolved placeholders until a Svelte language adapter exists.",
        "Dynamic route parameters are route templates; no parameter values are invented.",
      ],
    },
  };
}

function resolveTsImport(fromFile: string, spec: string) {
  if (!spec.startsWith(".")) return undefined;
  const base = resolve(app, dirname(fromFile), spec);
  for (const candidate of [
    base,
    `${base}.ts`,
    `${base}.tsx`,
    join(base, "index.ts"),
    join(base, "index.tsx"),
  ]) {
    if (existsSync(candidate) && statSync(candidate).isFile() && candidate.startsWith(app))
      return rel(candidate);
  }
  return undefined;
}

function findAngularRoutesEntry() {
  const tsFiles = globSync("src/**/*.ts", {
    cwd: app,
    exclude: (path: string) => path.includes("node_modules") || /\.(spec|test)\.ts$/.test(path),
  }).sort();
  for (const file of tsFiles) {
    const text = readFileSync(join(app, file), "utf8");
    const provide = text.match(/provideRouter\s*\(\s*([A-Za-z_$][\w$]*)/);
    if (!provide) continue;
    const importRe = new RegExp(
      `import\\s*\\{[^}]*\\b${provide[1]}\\b[^}]*\\}\\s*from\\s*["']([^"']+)["']`,
    );
    const spec = text.match(importRe)?.[1];
    const resolved = spec && resolveTsImport(file, spec);
    if (resolved) return resolved;
  }
  for (const candidate of [
    "src/app/app.routes.ts",
    "src/app/app-routing.module.ts",
    "src/app/routes.ts",
  ]) {
    if (existsSync(join(app, candidate))) return candidate;
  }
  return undefined;
}

function looksLikeRouteModule(file: string) {
  try {
    return /export\s+(?:const|let|var)\s+routes\b|export\s+default\s+routes\b/.test(
      readFileSync(file, "utf8"),
    );
  } catch {
    return false;
  }
}

function extractImportSpec(fn: unknown) {
  if (typeof fn !== "function") return undefined;
  return Function.prototype.toString
    .call(fn)
    .match(/import\(\s*["'`]([^"'`]+)["'`][\s\S]*?\)/)?.[1];
}
function extractImportMember(fn: unknown) {
  if (typeof fn !== "function") return undefined;
  const source = Function.prototype.toString.call(fn);
  const then = source.slice(source.indexOf(".then"));
  const tail = then.includes("=>") ? then.slice(then.lastIndexOf("=>") + 2) : then;
  return tail.match(/[A-Za-z_$][\w$]*\.([A-Za-z_$][\w$]*)/)?.[1];
}

function packageRequire(packageName: string) {
  try {
    let directory = dirname(projectRequire.resolve(packageName));
    for (;;) {
      const manifest = join(directory, "package.json");
      if (existsSync(manifest)) {
        try {
          if (JSON.parse(readFileSync(manifest, "utf8")).name === packageName)
            return createRequire(manifest);
        } catch {}
      }
      const parent = dirname(directory);
      if (parent === directory) return undefined;
      directory = parent;
    }
  } catch {
    return undefined;
  }
}

function projectEsbuild() {
  try {
    return projectRequire("esbuild");
  } catch {
    for (const packageName of ["@angular/build", "@angular-devkit/build-angular"]) {
      const nested = packageRequire(packageName);
      if (!nested) continue;
      try {
        return nested("esbuild");
      } catch {}
    }
    return undefined;
  }
}

async function extractAngular(): Promise<Extraction | undefined> {
  const pkgPath = join(app, "package.json");
  if (!existsSync(pkgPath)) return undefined;
  const pkg = JSON.parse(readFileSync(pkgPath, "utf8"));
  const usesRouter = ["dependencies", "devDependencies", "peerDependencies"].some(
    (key) => pkg[key]?.["@angular/router"],
  );
  if (!usesRouter) return undefined;
  const entry = findAngularRoutesEntry();
  if (!entry)
    throw new Error("router package is installed, but no route configuration entry was found");
  const esbuild = projectEsbuild();
  if (!esbuild) {
    throw new Error(
      "the project build toolchain does not expose esbuild for route-config execution",
    );
  }
  const outdir = mkdtempSync(join(tmpdir(), "dui-route-inventory-"));
  try {
    const plugin = {
      name: "dui-route-inventory-dynamic-imports",
      setup(build: Any) {
        build.onResolve({ filter: /^\./ }, (args: Any) => {
          if (args.kind !== "dynamic-import") return undefined;
          const base = resolve(dirname(args.importer), args.path);
          const target = [base, `${base}.ts`, `${base}.tsx`, join(base, "index.ts")].find(
            (candidate) => existsSync(candidate) && statSync(candidate).isFile(),
          );
          if (target && looksLikeRouteModule(target)) return undefined;
          return { path: args.path, external: true };
        });
      },
    };
    const built = await esbuild.build({
      entryPoints: [join(app, entry)],
      bundle: true,
      splitting: true,
      format: "esm",
      platform: "node",
      target: "es2022",
      outdir,
      write: true,
      metafile: true,
      sourcemap: false,
      minify: false,
      treeShaking: false,
      logLevel: "silent",
      plugins: [plugin],
    });
    const expectedEntry = resolve(app, entry).replaceAll("\\", "/");
    const outputRows = Object.entries(built.metafile.outputs).filter(
      ([, value]: Any) => value.entryPoint,
    );
    const outputEntry = (
      outputRows.find(
        ([, value]: Any) =>
          resolve(String(value.entryPoint)).replaceAll("\\", "/") === expectedEntry,
      ) ?? outputRows.find(([key]) => !basename(String(key)).startsWith("chunk-"))
    )?.[0];
    if (!outputEntry)
      throw new Error("route configuration build did not emit the configured entry module");
    if (typeof (globalThis as Any).$localize !== "function") {
      try {
        projectRequire("@angular/localize/init");
      } catch {
        (globalThis as Any).$localize = (parts: TemplateStringsArray, ...values: unknown[]) =>
          parts.reduce(
            (text, part, index) => text + part + (index ? String(values[index - 1] ?? "") : ""),
            "",
          );
      }
    }
    const namespace = await import(pathToFileURL(resolve(outdir, outputEntry)).href);
    const rootRoutes = namespace.routes ?? namespace.default;
    if (!Array.isArray(rootRoutes))
      throw new Error(`${entry} did not export an executable route array`);
    const writer = new ModelWriter();
    writer.file(entry, "typescript");
    let redirects = 0;
    let unsupported = 0;

    function componentFor(route: Any, moduleFile: string) {
      if (typeof route.loadComponent === "function") {
        const spec = extractImportSpec(route.loadComponent);
        const member = extractImportMember(route.loadComponent);
        const source = spec ? resolveTsImport(moduleFile, spec) : undefined;
        if (source) {
          return writer.component(
            source,
            member,
            "Angular component expansion is not implemented; this is route inventory evidence",
          );
        }
        return undefined;
      }
      return undefined;
    }
    async function childRoutes(route: Any) {
      if (typeof route.loadChildren !== "function") return { routes: route.children };
      try {
        const loaded = await route.loadChildren();
        return {
          routes: Array.isArray(loaded) ? loaded : (loaded.routes ?? loaded.default),
          moduleSpec: extractImportSpec(route.loadChildren),
          error: undefined,
        };
      } catch (error) {
        return {
          routes: undefined,
          moduleSpec: extractImportSpec(route.loadChildren),
          error: String(error),
        };
      }
    }
    async function visit(
      routes: Any[],
      parent: string,
      moduleFile: string,
      inherited: string[],
      depth: number,
    ) {
      if (depth > 24) {
        writer.diagnostics.push({
          code: "unresolved-route",
          message: `${parent}: lazy route graph exceeds the bounded recursion depth`,
          location: null,
        });
        writer.unresolved += 1;
        return;
      }
      for (const route of routes) {
        if (!route || typeof route !== "object") continue;
        const rawPath = typeof route.path === "string" ? route.path : "";
        const base = joinRoute(parent, rawPath);
        if (typeof route.matcher === "function") {
          unsupported += 1;
          writer.diagnostics.push({
            code: "unsupported-route",
            message: `${base}: function-matched routes cannot be represented as static route templates`,
            location: writer.baseLocation(moduleFile),
          });
          continue;
        }
        if (rawPath === "**" || rawPath.endsWith("/**") || rawPath.includes("*")) {
          unsupported += 1;
          writer.diagnostics.push({
            code: "unsupported-route",
            message: `${base}: wildcard routes are not named screens`,
            location: writer.baseLocation(moduleFile),
          });
          continue;
        }
        if (typeof route.redirectTo === "string") {
          redirects += 1;
          const target = joinRoute(parent, route.redirectTo);
          writer.diagnostics.push({
            code: "redirect-route",
            message: `${base} redirects to ${target}`,
            location: writer.baseLocation(moduleFile),
          });
          continue;
        }
        const own = componentFor(route, moduleFile);
        const chain = [...inherited];
        if (own && (Array.isArray(route.children) || typeof route.loadChildren === "function"))
          chain.push(own.id);
        const loaded = await childRoutes(route);
        let childModule = loaded.moduleSpec
          ? resolveTsImport(moduleFile, loaded.moduleSpec)
          : undefined;
        if (!childModule && loaded.moduleSpec) {
          const chunkKey = String(loaded.moduleSpec).replace(/^\.\//, "");
          const output = Object.entries(built.metafile.outputs).find(
            ([key]) =>
              key.replace(/^\.\//, "") === chunkKey || basename(key) === basename(chunkKey),
          );
          const input = (output?.[1] as Any)?.entryPoint;
          if (input) childModule = rel(resolve(String(input)));
        }
        let exactChild = false;
        if (Array.isArray(loaded.routes)) {
          const before = writer.screens.length;
          const childFile = childModule ?? moduleFile;
          if (childModule) writer.file(childModule, "typescript");
          await visit(loaded.routes, base, childFile, chain, depth + 1);
          exactChild = writer.screens
            .slice(before)
            .some((screen) => screen.route === base || screen.routeTemplate === base);
        } else if (typeof route.loadChildren === "function") {
          const reason = `lazy route module could not be executed: ${loaded.error ?? "module did not export a route array"}`;
          writer.diagnostics.push({
            code: "unresolved-route",
            message: `${base}: ${reason}`,
            location: writer.baseLocation(moduleFile),
          });
          const unresolved = writer.unresolvedComponent(base, moduleFile, reason);
          const parameterized = base.split("/").some((segment) => segment.startsWith(":"));
          writer.screens.push({
            id: `route:${base}`,
            name: `${routeName(base)} (unresolved)`,
            ...(parameterized ? { routeTemplate: base } : { route: base }),
            component: unresolved.id,
            origin: "syntax",
            location: unresolved.location,
          });
          continue;
        }
        const declares = typeof route.path === "string" || route.index === true;
        if (!declares || exactChild) continue;
        const hasChildren = Array.isArray(loaded.routes) && loaded.routes.length > 0;
        if (hasChildren) continue;
        const parameter = base.split("/").some((segment) => segment.startsWith(":"));
        const screenRoute = base;
        const component =
          own ??
          writer.unresolvedComponent(
            screenRoute,
            moduleFile,
            "executed route does not expose a provable component",
          );
        writer.screens.push({
          id: `route:${screenRoute}`,
          name: own ? routeName(screenRoute) : `${routeName(screenRoute)} (unresolved)`,
          ...(parameter ? { routeTemplate: screenRoute } : { route: screenRoute }),
          component: component.id,
          ...(inherited.length ? { layoutChain: inherited } : {}),
          origin: "syntax",
          location: component.location,
        });
      }
    }
    await visit(rootRoutes, "", entry, [], 0);
    if (!writer.screens.length)
      throw new Error("executed router configuration did not declare any screens");
    return {
      model: writer.finish("dui-route-inventory-angular"),
      discovery: {
        kind: "framework-route-inventory",
        evidence: entry,
        execution: "project-build-tool",
        declared: writer.screens.length,
        unresolved: writer.unresolved,
        redirects,
        unsupported,
        limitations: [
          "The route configuration module graph was bundled with the project's installed build dependency and executed without a browser. Lazy route modules were executed; component rendering remains an unresolved placeholder until an Angular language adapter exists.",
          "Parameterized routes are route templates; no parameter values are invented. Redirects and wildcard routes are diagnostics rather than screens.",
        ],
      },
    };
  } finally {
    rmSync(outdir, { recursive: true, force: true });
  }
}

const extractors = [extractSvelteKit, extractAngular];
for (const extract of extractors) {
  try {
    const result = await extract();
    if (result) {
      console.log(JSON.stringify({ status: "ok", ...result }));
      process.exit(0);
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    console.log(JSON.stringify({ status: "error", message }));
    process.exit(0);
  }
}
console.log(JSON.stringify({ status: "unsupported" }));
