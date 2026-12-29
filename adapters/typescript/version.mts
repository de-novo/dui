// Only Node can resolve conditional package exports and read the live TS6
// wrapper API. Rust supplies the requests and interprets resolution failures.
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { join } from "node:path";
const [directory, requests] = process.argv.slice(1);
const require = createRequire(join(directory, "package.json"));
if (requests) {
  const names: string[] = JSON.parse(readFileSync(requests, "utf8"));
  process.stdout.write(
    JSON.stringify(
      names.map((name) => {
        try {
          return { path: require.resolve(name) };
        } catch (error) {
          return { code: (error as NodeJS.ErrnoException).code, error: String(error) };
        }
      }),
    ),
  );
} else {
  process.stdout.write(require(directory).version);
}
