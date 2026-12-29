// Resolve modules through the package that brings them into a strict package-manager tree.
// Direct project dependencies win; framework dependencies (for example Astro's Vite) are
// resolved from the framework package, which is where pnpm exposes its dependency edge.
import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

export function packageJsonPath(start: string, name: string): string | undefined {
  try {
    return createRequire(start).resolve(`${name}/package.json`);
  } catch {
    return undefined;
  }
}

export function resolveFromPackage(
  start: string,
  packageName: string,
  specifier: string,
): string | undefined {
  const manifest = packageJsonPath(start, packageName);
  if (!manifest) return undefined;
  try {
    return createRequire(manifest).resolve(specifier);
  } catch {
    return undefined;
  }
}

function declaredPackages(app: string): string[] {
  try {
    const pkg = JSON.parse(readFileSync(join(app, "package.json"), "utf8")) as {
      dependencies?: Record<string, string>;
      devDependencies?: Record<string, string>;
    };
    return [
      ...new Set([
        ...Object.keys(pkg.dependencies ?? {}),
        ...Object.keys(pkg.devDependencies ?? {}),
      ]),
    ].sort();
  } catch {
    return [];
  }
}

export function resolveViteEntry(app: string): string {
  const appPackage = join(app, "package.json");
  const appRequire = createRequire(appPackage);
  try {
    return appRequire.resolve("vite");
  } catch {
    // Strict pnpm trees intentionally hide transitive dependencies from the project root.
  }
  const declared = declaredPackages(app);
  const frameworks = ["astro", ...declared.filter((name) => name !== "astro")];
  for (const framework of frameworks) {
    const resolved = resolveFromPackage(appPackage, framework, "vite");
    if (resolved) return resolved;
  }
  throw Error(
    "Cannot find module 'vite' from the app package or its declared framework packages; install vite or the framework integration that provides it",
  );
}

export function viteVersion(app: string, viteEntry: string): string {
  let dir = dirname(viteEntry);
  for (let depth = 0; depth < 8; depth += 1) {
    const candidate = join(dir, "package.json");
    if (existsSync(candidate)) {
      const pkg = JSON.parse(readFileSync(candidate, "utf8")) as {
        name?: string;
        version?: string;
      };
      if (pkg.name === "vite" && typeof pkg.version === "string") return pkg.version;
    }
    const parent = dirname(dir);
    if (parent === dir) break;
    dir = parent;
  }
  throw Error("resolved Vite entry has no vite/package.json");
}

export function assertSupportedViteVersion(version: string): number {
  const major = Number(version.split(".")[0]);
  if (!/^\d+\.\d+\.\d+$/.test(version) || major < 7) {
    throw Error("Vite 7.x+ required; found " + version);
  }
  return major;
}
