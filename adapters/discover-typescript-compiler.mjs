// JSON-lines driver used by the Rust shell so project compiler discovery has one implementation.
import {
  compilerProvenance,
  discoverTypeScriptCompiler,
} from "./typescript-compiler-discovery.mjs";

const [root, ...flags] = process.argv.slice(2);
if (!root) {
  process.stderr.write("discover-typescript-compiler requires a project root\n");
  process.exit(2);
}
const result = discoverTypeScriptCompiler(root, {
  allowTypeScript6: flags.includes("--allow-typescript6"),
});
for (const candidate of result.candidates) {
  if (candidate.directory) candidate.provenance = compilerProvenance(candidate);
}
if (result.compiler) result.compilerProvenance = compilerProvenance(result.compiler);
process.stdout.write(JSON.stringify(result) + "\n");
