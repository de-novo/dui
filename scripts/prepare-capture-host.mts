import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

// Select the same profile for preparation and execution. A command host may
// need generated routes before dui even starts planning the capture.
export function prepareCaptureHost(project: string, env: NodeJS.ProcessEnv) {
  const override = join(project, "dui.capture.json");
  const profile = existsSync(override) ? override : undefined;
  const manifest = profile ?? join(project, "dui.json");
  if (!existsSync(join(project, "package.json"))) return profile;

  const npm = (args: string[]) =>
    execFileSync("npm", args, { cwd: project, env, stdio: ["ignore", "inherit", "inherit"] });
  npm(["ci", "--no-audit", "--no-fund"]);
  if (existsSync(manifest)) {
    const spec = JSON.parse(readFileSync(manifest, "utf8"));
    if (spec.command && !spec.url) npm(["run", "build", "--if-present"]);
  }
  return profile;
}
