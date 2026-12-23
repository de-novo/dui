// Runs the cases of a motion fixture in a host that shows them, and writes the fixture anew.
import { execFile } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

export const path = (relative) => fileURLToPath(new URL("../../" + relative, import.meta.url));
export const read = (file) => JSON.parse(readFileSync(file, "utf8"));
/** The Swift files of a motion host: its own and those that both hosts have. */
export const sourcesOf = (host) =>
  [host, "motion-host-shared"].map((name) => path(`scripts/platforms/${name}/`)).flatMap((dir) => readdirSync(dir).filter((name) => name.endsWith(".swift")).map((name) => dir + name));
/** A host waits more than it works, so that a few of them run next to each other. */
const PARTS = 6;

/** What the host shows of the cases of one kind, in their order. Cases that go by the time of the
 * machine are run in one part, `alone`. */
export async function shownBy(host, kind, cases, { folder, alone = false }) {
  const count = alone ? 1 : Math.min(PARTS, cases.length);
  const parts = Array.from({ length: count }, (_, part) => cases.filter((_, index) => index % count === part));
  const found = await Promise.all(
    parts.map(async (part, index) => {
      const file = `${folder}${kind}-${index}.json`;
      writeFileSync(file, JSON.stringify({ [kind]: part }));
      const { stderr } = await promisify(execFile)(host, [file, file]);
      process.stderr.write(stderr);
      return read(file)[kind];
    }),
  );
  return cases.map((_, index) => found[index % count][Math.floor(index / count)]);
}

/** Writes a fixture with one line for each row, so that a change shows as that line. */
export function writeRows(file, source, groups, more = {}) {
  const lines = Object.entries(groups).map(([name, rows]) => `${JSON.stringify(name)}: [\n${rows.map((row) => JSON.stringify(row)).join(",\n")}\n]`);
  const facts = Object.entries({ source, ...more }).map(([name, value]) => `${JSON.stringify(name)}: ${JSON.stringify(value)}`);
  writeFileSync(file, `{${[...facts, ...lines].join(",\n")}}\n`);
}
