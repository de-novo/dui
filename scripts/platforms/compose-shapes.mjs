// Records the outlines of Material 3's named shapes from the library itself, with the Compose
// reference host: DUI_GRADLE=… JAVA_HOME=… GRADLE_USER_HOME=… node scripts/platforms/compose-shapes.mjs --write
// Without --write it fails when the library answers something else than the record.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { build, source } from "./compose-controls.mjs";

const path = (name) => fileURLToPath(new URL(`../../${name}`, import.meta.url));
// The named shapes, and the polygons that the converter's own calculation is tested against.
const OUTPUTS = {
  "rules/input/material-shapes.v1.json": ["shapes", "centers", "lists"],
  "fixtures/compose-polygons.json": ["polygons"],
};
const FACTS = path("target/compose-host/shapes.json");

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const classpath = build(process.env.DUI_GRADLE ?? "gradle");
  mkdirSync(path("target/compose-host"), { recursive: true });
  execFileSync(join(process.env.JAVA_HOME, "bin/java"), ["-cp", classpath, "ShapesKt", FACTS], { stdio: "inherit" });
  const facts = JSON.parse(readFileSync(FACTS, "utf8"));
  const lines = (entries) => `{\n${Object.entries(entries).map(([name, value]) => `    ${JSON.stringify(name)}: ${JSON.stringify(value)}`).join(",\n")}\n  }`;
  for (const [name, parts] of Object.entries(OUTPUTS)) {
    const text = `{\n  "schemaVersion": 1,\n  "source": ${JSON.stringify(source())},\n${parts.map((part) => `  "${part}": ${lines(facts[part])}`).join(",\n")}\n}\n`;
    if (process.argv.includes("--write")) writeFileSync(path(name), text);
    else if (readFileSync(path(name), "utf8") !== text) throw new Error(`the library answers something else than ${name}`);
  }
  console.log(`${Object.keys(facts.shapes).length} shapes, ${Object.keys(facts.polygons).length} polygons`);
}
