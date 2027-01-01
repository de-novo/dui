// Bundles modules with the esbuild that the project has installed. esbuild is a Node package and
// calls this process for each dynamic import, so Rust cannot call it. The Rust code in
// `crates/dui/src/route_inventory` chooses every option and reads every result.
import { existsSync, readFileSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
type Any = any;
type Followed = { suffixes: string[]; importer: string; pattern: string; except: string };
type Build = { options: Any; followed?: Followed };
const [jobFile] = process.argv.slice(2);
if (!jobFile) throw new Error("expected a job file");
const job: { app: string; packages: string[]; builds: Build[] } = JSON.parse(
  readFileSync(jobFile, "utf8"),
);

/** Node's own lookup, from the installed package with this name. */
function requireOf(from: NodeJS.Require, name: string) {
  let directory = dirname(from.resolve(name));
  for (;;) {
    const file = join(directory, "package.json");
    if (existsSync(file) && JSON.parse(readFileSync(file, "utf8")).name === name)
      return createRequire(file);
    if (dirname(directory) === directory) throw new Error(`${name} has no package.json`);
    directory = dirname(directory);
  }
}
function find(): Any {
  const project = createRequire(join(job.app, "package.json"));
  const places = [() => project, ...job.packages.map((name) => () => requireOf(project, name))];
  for (const place of places) {
    try {
      return place()("esbuild");
    } catch {}
  }
}
/** Leave a dynamic import as it is written, unless it opens a module that Rust wants to follow. */
function onlyFollowed({ suffixes, importer, pattern, except }: Followed) {
  const [followed, left] = [new RegExp(pattern), new RegExp(except)];
  const isNamed = (file: string, path: string) =>
    [...readFileSync(file, "utf8").matchAll(new RegExp(importer, "g"))].some((m) => m[1] === path);
  return {
    name: "dui-dynamic-imports",
    setup(build: Any) {
      build.onResolve({ filter: /^\./ }, (args: Any) => {
        if (args.kind !== "dynamic-import") return undefined;
        const base = resolve(dirname(args.importer), args.path);
        const file = suffixes
          .map((suffix) => base + suffix)
          .find((path) => existsSync(path) && statSync(path).isFile());
        const text = file ? readFileSync(file, "utf8") : "";
        const isRoutes = followed.test(text) || (file && isNamed(args.importer, args.path));
        if (isRoutes && !left.test(text)) return undefined;
        return { path: args.path, external: true };
      });
    },
  };
}
const esbuild = find();
const builds: Any[] = [];
for (const { options, followed } of esbuild ? job.builds : []) {
  try {
    const plugins = followed ? [onlyFollowed(followed)] : [];
    const { metafile } = await esbuild.build({ ...options, plugins });
    const outputs = Object.entries(metafile?.outputs ?? {});
    builds.push({ outputs: outputs.map(([file, { entryPoint }]: Any) => ({ file, entryPoint })) });
  } catch (error) {
    builds.push({ error: error instanceof Error ? error.message : String(error) });
  }
}
console.log(JSON.stringify({ found: Boolean(esbuild), builds }));
