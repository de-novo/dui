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
  const bytes = Buffer.from(input);
  // Attribute spans come from the XML parser, in byte order for this element.
  const span = (sources) => {
    const { syntax, location } = sources[0];
    const end = sources.at(-1).location.end;
    return {
      syntax,
      text: bytes.subarray(location.start, end).toString("utf8"),
      location: { ...location, end },
    };
  };
  return elements.map(({ facts, ...element }) => ({ ...element, ...convertElement(facts, span, { unordered: true }) }));
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  console.log(JSON.stringify(androidLayout(process.argv[2], readFileSync(0))));
}
