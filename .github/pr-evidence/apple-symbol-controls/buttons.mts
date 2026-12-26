import { valueModel } from "../../../adapters/render-gpui/scripts/value-models.mjs";
import { tableOfMac } from "../../../scripts/platforms/uikit-look.mjs";
import { view } from "../../../scripts/platforms/value-cases/given.mjs";
import { join } from "node:path";
import fs from "node:fs";
import { execFileSync } from "node:child_process";

export function button({ facts, width, height, id }) {
  const list = (entries) => entries.map(({ path, value }) => [path, value]);
  const root = view("SwiftUI", [0, 0, width, height], list(facts.parent), {
    children: [
      {
        view: "Button",
        control: { kind: "button", variant: "bordered-accent" },
        text: facts.text,
        facts: list(facts.child),
      },
    ],
  });
  return valueModel("uikit", 0, () => "#ffffff")(
    id,
    { sample: { root }, geometry: { frame: { width, height } } },
    "light",
    width,
    height,
  );
}
export function expand(dir, tool, paths) {
  const folder = join(dir, "looks");
  fs.mkdirSync(folder, { recursive: true });
  for (const name of fs.readdirSync("rules/controls"))
    if (name.endsWith(".v1.json"))
      fs.copyFileSync(join("rules/controls", name), join(folder, name));
  const mac = tableOfMac();
  fs.writeFileSync(join(folder, mac.look + ".v1.json"), JSON.stringify(mac));
  execFileSync(tool, ["--looks", folder, ...paths], { stdio: "inherit" });
}
