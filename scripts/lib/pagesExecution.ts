import fs from "node:fs";
import path from "node:path";

export type ViewportBuild = { kind: "next-dev" } | { kind: "vite-preview"; directory: string };

// Next snapshots carry their own runtime. Vite reads the pinned project's
// compiled output via the snapshot. Never treat a source index.html as a build.
export function viewportExecution(build: ViewportBuild | undefined, runDir: string) {
  if (!build) return false;
  const file = (name: string) => fs.statSync(name, { throwIfNoEntry: false })?.isFile() === true;
  if (!file(path.join(runDir, "snapshot.json"))) return false;
  if (build.kind === "next-dev")
    return (
      file(path.join(runDir, "source-inputs.json")) &&
      fs
        .statSync(path.join(runDir, "browserless-next"), { throwIfNoEntry: false })
        ?.isDirectory() === true
    );
  const assets = path.join(build.directory, "assets");
  if (
    !file(path.join(build.directory, "index.html")) ||
    !fs.statSync(assets, { throwIfNoEntry: false })?.isDirectory()
  )
    return false;
  return fs
    .readdirSync(assets, { withFileTypes: true })
    .some((entry) => entry.isFile() && /\.m?js$/.test(entry.name));
}
