// Lossless native and GPUI frames in display order. No synthesized transitions.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { sizes } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import { readPng, rgbaPixels } from "../../../adapters/render-gpui/scripts/png.mjs";

const home = import.meta.dirname;
const create = process.argv[2] === "--create";
const lines = ["clip\tframe\tstartMs\tfile\trgbaSHA256"];
for (const [w, h] of sizes)
  for (const s of [1, 2]) {
    const view = w + "x" + h + "-" + s;
    const clip = view + "x.mp4";
    const file = join(home, clip);
    const sources = [
      "draws/" + view + "-omitted.png",
      "captures/" + view + "-top-given.png",
      "draws/" + view + "-given.png",
      "captures/" + view + "-top-other.png",
      "draws/" + view + "-other.png",
    ];
    const paths = sources.map((src) => join(home, src));
    if (create) {
      const input = Buffer.concat(paths.map((path) => readFileSync(path)));
      execFileSync(
        "ffmpeg",
        [
          "-v",
          "error",
          "-n",
          "-threads",
          "2",
          "-filter_threads",
          "1",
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
          "2",
          "-g",
          "1",
          "-movflags",
          "+faststart",
          file,
        ],
        { input, timeout: 30000 },
      );
    }
    const meta = JSON.parse(
      execFileSync(
        "ffprobe",
        [
          "-v",
          "error",
          "-show_entries",
          "stream=codec_type,width,height,avg_frame_rate",
          "-of",
          "json",
          file,
        ],
        { encoding: "utf8" },
      ),
    );
    assert.deepEqual(meta.streams, [
      { codec_type: "video", width: w * s, height: h * s, avg_frame_rate: "2/1" },
    ]);
    const size = w * h * s * s * 4;
    const frames = execFileSync(
      "ffmpeg",
      [
        "-v",
        "error",
        "-threads",
        "2",
        "-filter_threads",
        "1",
        "-i",
        file,
        "-pix_fmt",
        "rgba",
        "-f",
        "rawvideo",
        "pipe:1",
      ],
      { maxBuffer: size * 6, timeout: 30000 },
    );
    assert.equal(frames.length, size * sources.length);
    paths.forEach((path, i) => {
      const original = rgbaPixels(readPng(path));
      assert.ok(frames.subarray(i * size, (i + 1) * size).equals(original), path);
      lines.push(
        [clip, i, i * 500, sources[i], createHash("sha256").update(original).digest("hex")].join(
          "\t",
        ),
      );
    });
  }
const table = join(home, "frames.tsv"),
  text = lines.join("\n") + "\n";
if (create) writeFileSync(table, text);
else assert.equal(readFileSync(table, "utf8"), text);
console.log(lines.length - 1, "lossless frames verified");
