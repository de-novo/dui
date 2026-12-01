// Writes the two Windows renderer columns. Every cell is generated from the merged
// schema + validate.rs derivation; the files are data, not hand-curated status tables.

import { writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
// @ts-expect-error Node executes .mts directly; the repo-wide adapter build does not enable allowImportingTsExtensions.
import { deriveCellsFromRepo } from "./derive-cells.mts";

const root = resolve(import.meta.dirname, "../../..");
const sourceModelCommit = "9475b38368e85616a27043f7e41d23fd42d6ea25";
const hostLimitation =
  "official-renderer proof not captured on this macOS arm64 development host; required proof environment: Windows 11, .NET 10.0 SDK/runtime, scale factor 1.0, font scale 1.0";

const renderers = [
  {
    platform: "windows-winui",
    renderer: {
      name: "WinUI 3",
      version: "Windows App SDK 2.7.0",
      environment: `${hostLimitation}, Windows App SDK 2.7.0`,
    },
  },
  {
    platform: "windows-wpf",
    renderer: {
      name: "Windows Presentation Foundation",
      version: ".NET 10.0 WPF",
      environment: `${hostLimitation}, .NET 10.0 WPF`,
    },
  },
] as const;

const { cells } = deriveCellsFromRepo(root);
for (const target of renderers) {
  const column = {
    schemaVersion: 1,
    platform: target.platform,
    renderer: target.renderer,
    sourceModelCommit,
    cells: cells.map((cell) => ({
      cell,
      status: "unsupported",
      reason: "no-official-renderer-proof",
    })),
  };
  const path = join(root, "rules/render", `${target.platform}.json`);
  writeFileSync(path, `${JSON.stringify(column, null, 2)}\n`);
  console.log(`${path}: ${cells.length} cells`);
}
