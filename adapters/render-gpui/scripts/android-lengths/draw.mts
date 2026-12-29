import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { join } from "node:path";
import { repoRoot, drawInDui } from "../chrome-models.mjs";
import { readPng } from "../png.mjs";
import { read } from "../metric-lengths/flutter.mts";
import type { Report } from "../metric-lengths/proof.mts";
import type { Doc } from "./model.mts";

export async function draw(out: string, w: number, h: number, z: number, docs: Map<string, Doc>) {
  fs.mkdirSync(out, { recursive: true });
  const jobs: string[] = [],
    args: string[] = [];
  for (const [name, doc] of docs) {
    const file = join(out, name);
    fs.writeFileSync(file + ".json", JSON.stringify(doc), { flag: "wx" });
    args.push(file + ".json", file + ".expanded");
    jobs.push([file + ".expanded", file + ".png", w, h, z, z].join("\t"));
  }
  assert.ok(jobs.length > 0);
  execFileSync(join(repoRoot, "target/debug/examples/expand_controls"), args, { stdio: "inherit" });
  const list = join(out, "jobs.tsv");
  fs.writeFileSync(list, jobs.join("\n") + "\n");
  await drawInDui(list, { plainGlyphs: true });
}
export const report = (out: string, name: string): Report => read(join(out, name + ".png.json"));
export function image(out: string, name: string) {
  const png = readPng(join(out, name + ".png"));
  if (png.channels === 4) return png;
  const pixels = Buffer.alloc(png.width * png.height * 4, 255);
  for (let i = 0; i < png.width * png.height; i++)
    pixels.set(png.pixels.subarray(i * 3, i * 3 + 3), i * 4);
  return { ...png, pixels, channels: 4 as const };
}
export function retained(full: ReturnType<typeof image>, old: ReturnType<typeof image>) {
  assert.ok(full.width >= old.width && full.height >= old.height);
  for (let y = 0; y < old.height; y++) {
    const start = y * full.width * 4;
    assert.ok(
      Buffer.compare(
        full.pixels.subarray(start, start + old.width * 4),
        old.pixels.subarray(y * old.width * 4, (y + 1) * old.width * 4),
      ) === 0,
      "retained SDK crop changed",
    );
  }
}
