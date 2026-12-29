// The model and removal come from the existing converter and tool path.
// Use the same scene, bitmap and geometry for the two isTemplate values.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { model, removal } from "../apple-symbol-modes/model.mts";
import type { Row } from "../apple-symbol-modes/records.mts";
import type { Sheet } from "./sheets.mts";
const [, , dir, tool] = process.argv;
const sheets: Sheet[] = JSON.parse(readFileSync(join(dir, "facts.json"), "utf8"));
const jobs: string[] = [];
const witness = [];
for (const sheet of sheets) {
  const { id, width, height, side, scale, scheme, calls, background } = sheet;
  const bytes = readFileSync(join(dir, "mask-" + scale + ".png")).toString("base64");
  function row(name: string): Row {
    const call = calls.find((c) => c.case === name);
    assert.ok(call);
    const fact = (path: string, value: unknown) => ({ platform: "macOS", path, value });
    return {
      id,
      width,
      height,
      scale,
      index: 0,
      series: "tint",
      variant: name,
      facts: {
        width: side,
        height: side,
        template: bytes,
        parent: [],
        child: [
          fact("AppKit.NSImage.template", call.template),
          ...call.assignments.map((value) => fact("AppKit.NSImageView.contentTintColor", value)),
        ],
      },
    };
  }
  const template = calls[0].template;
  for (const variant of template ? ["initial", "tint", "reset", "removed"] : ["initial"]) {
    const doc = variant === "removed" ? removal(row("reset"), row("tint")) : model(row(variant));
    doc.documentStyle.colorScheme = scheme;
    const root = doc.components[0].root;
    const back = root.style.find((d) => d.property === "background");
    assert.ok(back);
    back.value = { kind: "color", value: "#" + Buffer.from(background).toString("hex") };
    const values = root.children[0].style
      .filter((d) => d.property === "contentTintColor")
      .map((d) => d.value);
    const tint = { kind: "color", value: "#207ebcff" };
    assert.deepEqual(
      values,
      variant === "initial"
        ? []
        : variant === "reset"
          ? [tint, { kind: "keyword", value: "none" }]
          : [tint],
    );
    const base = join(dir, id + "-" + variant);
    writeFileSync(base + ".json", JSON.stringify(doc));
    jobs.push([base + ".json", base + "-gpui.png", width, height, scale].join("\t"));
    if (template && variant === "initial") {
      const other = JSON.parse(
        readFileSync(join(dir, id.replace("template", "ordinary") + "-initial.json"), "utf8"),
      );
      assert.notEqual(doc.files[0].sha256, other.files[0].sha256);
      assert.deepEqual(doc.components, other.components);
      assert.deepEqual(doc.documentStyle, other.documentStyle);
    }
    witness.push({ id, variant, values });
  }
}
assert.equal(jobs.length, 40);
const list = join(dir, "jobs.tsv");
writeFileSync(list, jobs.join("\n") + "\n");
writeFileSync(join(dir, "styles.jsonl"), witness.map((r) => JSON.stringify(r)).join("\n") + "\n");
execFileSync(tool, [list], { env: { ...process.env, DUI_DRAW_BOXES: "1" }, stdio: "inherit" });
