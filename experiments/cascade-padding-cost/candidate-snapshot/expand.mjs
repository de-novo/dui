// Linked execution of npm lightningcss 1.33.0 on the authored CSS bytes.
// This file does not read a decision map. Each run calls transform() once.
import { createHash, randomUUID } from "node:crypto";
import { createRequire } from "node:module";
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { transform } from "lightningcss";

const require = createRequire(import.meta.url);

function packageRoot(name) {
  let dir = dirname(require.resolve(name));
  while (!existsSync(join(dir, "package.json"))) {
    const parent = dirname(dir);
    if (parent === dir) throw new Error(`package.json for ${name}`);
    dir = parent;
  }
  return dir;
}

function readPackage(name) {
  const packageJson = realpathSync(join(packageRoot(name), "package.json"));
  const pkg = JSON.parse(readFileSync(packageJson, "utf8"));
  return { pkg, packageJson };
}

function bindingPackage() {
  const parts = [process.platform, process.arch];
  if (process.platform === "linux") {
    const { MUSL, familySync } = require("detect-libc");
    const family = familySync();
    if (family === MUSL) parts.push("musl");
    else if (process.arch === "arm") parts.push("gnueabihf");
    else parts.push("gnu");
  } else if (process.platform === "win32") {
    parts.push("msvc");
  }
  const name = `lightningcss-${parts.join("-")}`;
  const { pkg, packageJson } = readPackage(name);
  return {
    name: pkg.name,
    version: pkg.version,
    license: pkg.license ?? null,
    packageJson,
  };
}

function stable(value) {
  if (Array.isArray(value)) return value.map(stable);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((key) => [key, stable(value[key])]));
  }
  return value;
}

export function expandCss(cssBytes) {
  const css = Buffer.isBuffer(cssBytes) ? cssBytes : Buffer.from(cssBytes);
  const { pkg } = readPackage("lightningcss");
  const binding = bindingPackage();
  const fromDeclaration = [];
  const declarations = [];
  let declarationVisitorCalls = 0;
  let ruleVisitorCalls = 0;
  const result = transform({
    filename: "built.css",
    code: css,
    errorRecovery: false,
    visitor: {
      Declaration(decl) {
        declarationVisitorCalls += 1;
        fromDeclaration.push(JSON.parse(JSON.stringify(decl)));
      },
      Rule(rule) {
        if (rule.type !== "style") return;
        ruleVisitorCalls += 1;
        const block = rule.value?.declarations ?? {};
        const ruleLoc = rule.value?.loc ?? null;
        for (const decl of block.declarations ?? []) {
          declarations.push({
            important: false,
            ruleLoc,
            property: decl.property,
            value: JSON.parse(JSON.stringify(decl.value)),
          });
        }
        for (const decl of block.importantDeclarations ?? []) {
          declarations.push({
            important: true,
            ruleLoc,
            property: decl.property,
            value: JSON.parse(JSON.stringify(decl.value)),
          });
        }
      },
    },
  });
  const declarationBodies = declarations.map((decl) => ({ property: decl.property, value: decl.value }));
  const declarationsMatchVisitor =
    JSON.stringify(stable(declarationBodies)) === JSON.stringify(stable(fromDeclaration));
  return {
    lookupFile: null,
    executionId: randomUUID(),
    packageName: pkg.name,
    version: pkg.version,
    license: pkg.license ?? null,
    binding,
    transformCalls: 1,
    declarationVisitorCalls,
    ruleVisitorCalls,
    declarationsMatchVisitor,
    warningCount: (result.warnings ?? []).length,
    cssSha256: createHash("sha256").update(css).digest("hex"),
    cssBytes: css.length,
    declarations,
  };
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href;
if (isMain) {
  try {
    const css = readFileSync(0);
    process.stdout.write(`${JSON.stringify(expandCss(css))}\n`);
  } catch (error) {
    console.error(error instanceof Error ? error.stack ?? error.message : String(error));
    process.exit(1);
  }
}
