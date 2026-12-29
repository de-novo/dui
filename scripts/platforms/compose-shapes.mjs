// Records the outlines of Material 3's named shapes from the library itself, with the Compose
// reference host: DUI_GRADLE=… JAVA_HOME=… GRADLE_USER_HOME=… node scripts/platforms/compose-shapes.mjs --write
// Without --write it fails when the library answers something else than the record.
import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { build, source } from "./compose-controls.mjs";

const path = (name) => fileURLToPath(new URL(`../../${name}`, import.meta.url));
const FACTS = path("target/compose-host/shapes.json");

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const classpath = build(process.env.DUI_GRADLE ?? "gradle");
  mkdirSync(path("target/compose-host"), { recursive: true });
  execFileSync(join(process.env.JAVA_HOME, "bin/java"), ["-cp", classpath, "ShapesKt", FACTS], { stdio: "inherit" });
  // The Rust command has the records and compares or writes them.
  const look = ["run", "--quiet", "--locked", "-p", "dui-native-map", "--example", "android-looks", "--"];
  const write = process.argv.includes("--write") ? ["--write"] : [];
  execFileSync("cargo", [...look, "shapes", FACTS, source(), ...write], { cwd: path(""), stdio: "inherit" });
}
