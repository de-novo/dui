import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { repoRoot } from "../chrome-models.mjs";
import { resources } from "./controls.mts";

export async function capture(out: string, prepare = resources) {
  const platform = join(repoRoot, "scripts/platforms/android-controls.mjs");
  const { build, command, ROOT } = await import(pathToFileURL(platform).href);
  const res = join(out, "res");
  prepare(res);
  const cp = build();
  execFileSync(
    command("java"),
    [
      "-Djava.awt.headless=true",
      "-Xmx2g",
      "-cp",
      cp,
      "dui.host.LengthWindows",
      join(ROOT, "platform"),
      res,
      join(out, "sdk"),
      "--shapes",
    ],
    { stdio: "inherit" },
  );
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  assert.equal(process.argv.length, 3, "expected an empty output directory");
  await capture(resolve(process.argv[2]));
}
