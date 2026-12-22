import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import { convertElement } from "./convert.mjs";

export function androidLayout(file, input) {
  const script = fileURLToPath(
    new URL("../../adapters/native-map/android_xml.py", import.meta.url),
  );
  const elements = JSON.parse(
    execFileSync("python3", ["-I", script, "--", file], {
      input,
      encoding: "utf8",
      maxBuffer: 32 * 1024 * 1024,
      stdio: ["pipe", "pipe", "pipe"],
    }),
  );
  return elements.map(({ facts, ...element }) => ({ ...element, ...convertElement(facts) }));
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  console.log(JSON.stringify(androidLayout(process.argv[2], readFileSync(0))));
}
