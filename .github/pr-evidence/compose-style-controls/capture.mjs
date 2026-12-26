// Run the repository's official layoutlib host with just the independent
// Compose controls. Use a separate output directory from any prior capture.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import assert from "node:assert/strict";
import { build, command, ROOT } from "../../../scripts/platforms/android-controls.mjs";
assert(process.argv.includes("--compose"));
const library = path.join(ROOT, "compose"),
  out = path.join(library, "drawn");
assert(!fs.existsSync(out), "use a fresh DUI_ANDROID_HOST with no compose/drawn");
const classpath = build();
execFileSync(
  command("java"),
  [
    "-Djava.awt.headless=true",
    "-Xmx2g",
    "-Ddui.library=" + library,
    "-Ddui.design=DEVICE",
    "-Ddui.cases=dui.host.LengthCases",
    "-Ddui.controlFont=" + path.resolve("adapters/render-gpui/fonts/DroidSansFallback.ttf"),
    "-cp",
    classpath,
    "dui.host.Host",
    path.join(ROOT, "platform"),
    out,
    "0/1",
  ],
  { stdio: "inherit" },
);
