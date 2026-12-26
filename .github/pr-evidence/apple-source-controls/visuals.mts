// Decode every stored frame to RGBA and compare it with the original SDK
// and GPUI measurement rows. No reference is reconstructed from GPUI.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { checkRows, type Row } from "./source.mts";

const proof = import.meta.dirname;
const creating = process.argv[2] === "--create";
assert.ok(creating ? process.argv.length === 5 : process.argv.length === 2);
const raw = process.argv[3];
const archive = creating ? process.argv[4] : join(proof, "visuals");
const rows: Row[] = readFileSync(join(proof, "facts.jsonl"), "utf8")
  .trimEnd()
  .split("\n")
  .map((line) => JSON.parse(line));
checkRows(rows);
const stages = ["before", "after"] as const;
const sources = ["sdk", ...stages] as const;
type Source = (typeof sources)[number];
const file = (r: Row, source: Source) => `${r.width}x${r.height}/${source}/${r.id}.png`;
const sha = (pixels: Uint8Array) => createHash("sha256").update(pixels).digest("hex");

function scores(stage: string) {
  const [header, ...lines] = readFileSync(join(proof, stage + ".tsv"), "utf8")
    .trimEnd()
    .split("\n");
  assert.ok(header.startsWith("id\tnativeSHA256\tgpuiSHA256\t"));
  const table = new Map(
    lines.map((line) => {
      const [id, sdk, drawn] = line.split("\t");
      return [id, { sdk, drawn }] as const;
    }),
  );
  assert.equal(lines.length, 72);
  assert.deepEqual(
    [...table.keys()],
    rows.map((row) => row.id),
  );
  return table;
}
const before = scores("before"),
  after = scores("after");
const hashes = new Map<string, string>();
if (creating) mkdirSync(archive);
for (const row of rows) {
  const { width, height, scale, id } = row;
  const old = before.get(id),
    now = after.get(id);
  assert.ok(old && now);
  assert.equal(old.sdk, now.sdk, id);
  const expected = { sdk: old.sdk, before: old.drawn, after: now.drawn };
  for (const source of sources) {
    const name = file(row, source);
    const path = join(archive, name);
    if (creating) {
      mkdirSync(join(archive, `${width}x${height}`, source), { recursive: true });
      if (source === "sdk") {
        const rgba = readFileSync(join(raw, "raw", id + ".rgba"));
        assert.equal(sha(rgba), expected.sdk, id);
        writePng(path, width * scale, height * scale, rgba);
      } else copyFileSync(join(raw, source + "-png", id + ".png"), path);
    }
    const image = readPng(path);
    assert.deepEqual(
      [image.width, image.height, image.channels],
      [width * scale, height * scale, 4],
      name,
    );
    const hash = sha(image.pixels);
    assert.equal(hash, expected[source], name);
    hashes.set(name, hash);
  }
}

function encode(path: string, names: string[]) {
  const input = Buffer.concat(names.map((name) => readFileSync(join(archive, name))));
  execFileSync(
    "ffmpeg",
    [
      "-v",
      "error",
      "-n",
      "-filter_threads",
      "1",
      "-threads",
      "2",
      "-f",
      "image2pipe",
      "-framerate",
      "2",
      "-c:v",
      "png",
      "-i",
      "pipe:0",
      "-an",
      "-c:v",
      "libx264rgb",
      "-pix_fmt",
      "rgb24",
      "-crf",
      "0",
      "-threads",
      "3",
      "-g",
      "1",
      "-movflags",
      "+faststart",
      path,
    ],
    { input },
  );
}

function decoded(path: string, width: number, height: number) {
  const probe = execFileSync(
    "ffprobe",
    [
      "-v",
      "error",
      "-show_entries",
      "stream=codec_type,width,height,avg_frame_rate",
      "-of",
      "json",
      path,
    ],
    { encoding: "utf8" },
  );
  assert.deepEqual(JSON.parse(probe).streams, [
    { codec_type: "video", width, height, avg_frame_rate: "2/1" },
  ]);
  const lines = execFileSync(
    "ffmpeg",
    [
      "-v",
      "error",
      "-filter_threads",
      "1",
      "-threads",
      "2",
      "-i",
      path,
      "-fps_mode",
      "passthrough",
      "-threads",
      "2",
      "-pix_fmt",
      "rgba",
      "-f",
      "framehash",
      "-hash",
      "sha256",
      "-",
    ],
    { encoding: "utf8" },
  );
  return lines
    .trimEnd()
    .split("\n")
    .filter((s) => !s.startsWith("#"))
    .map((line, i) => {
      const [stream, dts, pts, duration, bytes, hash] = line.split(",").map((s) => s.trim());
      assert.deepEqual([stream, dts, pts, duration, bytes].map(Number), [
        0,
        i,
        i,
        1,
        width * height * 4,
      ]);
      return hash;
    });
}

const frames = ["clip\tframe\tstartMs\tsourcePNG\tnativeSHA256\tdecodedRGBASHA256"];
for (const [width, height] of [
  [390, 844],
  [1440, 920],
])
  for (const scale of [1, 2]) {
    const clip = `${width}x${height}/${scale}x.mp4`;
    const path = join(archive, clip);
    const palette = rows.filter(
      (r) => r.width === width && r.scale === scale && r.series !== "copies",
    );
    const names = palette.flatMap((r) => stages.map((s) => file(r, s)));
    assert.equal(names.length, 24);
    if (creating) encode(path, names);
    const output = decoded(path, width * scale, height * scale);
    assert.equal(output.length, names.length);
    for (const [i, name] of names.entries()) {
      assert.equal(output[i], hashes.get(name), name);
      const sdk = hashes.get(file(palette[Math.floor(i / 2)], "sdk"));
      frames.push([clip, i, i * 500, name, sdk, output[i]].join("\t"));
    }
    console.log(clip, output.length, "exact frames");
  }
const manifest = join(archive, "frames.tsv");
const content = frames.join("\n") + "\n";
if (creating) writeFileSync(manifest, content, { flag: "wx" });
assert.equal(readFileSync(manifest, "utf8"), content);
assert.equal(
  readdirSync(archive, { recursive: true }).filter((name) => name.endsWith(".png")).length,
  216,
);
console.log(hashes.size, "full-size PNGs match both sets of 72 measurements");
