// Preserve Node's installed ICU locale and collation for equal route names.
import { createInterface } from "node:readline";
for await (const line of createInterface({ input: process.stdin })) {
  const { paths }: { paths: string[] } = JSON.parse(line);
  process.stdout.write(JSON.stringify({ result: paths.sort((a, b) => a.localeCompare(b)) }) + "\n");
}
