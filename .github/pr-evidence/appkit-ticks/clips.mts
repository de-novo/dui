// Preserve the full, unscaled RGBA captures and verify every decoded frame.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const home = import.meta.dirname;
const order = [
  "before",
  "above",
  "below",
  "ends",
  "plain",
  "above",
  "sdk-above",
  "nested",
  "removed",
  "alternate",
  "nested",
  "sdk-nested",
];
for (const [w, h] of [
  [390, 844],
  [1440, 920],
])
  for (const z of [1, 2]) {
    const view = w + "x" + h + "-" + z;
    const path = join(home, view + "x.mp4");
    const png = order.map((name) => join(home, view + "-" + name + ".png"));
    const options = ["-v", "error", "-threads", "1", "-filter_threads", "1"];
    if (process.argv.includes("--create")) {
      const input = Buffer.concat(png.map((file) => fs.readFileSync(file)));
      execFileSync(
        "ffmpeg",
        [
          ...options,
          "-n",
          "-f",
          "image2pipe",
          "-framerate",
          "2",
          "-c:v",
          "png",
          "-i",
          "-",
          "-an",
          "-c:v",
          "libx264rgb",
          "-pix_fmt",
          "rgb24",
          "-crf",
          "0",
          "-threads",
          "1",
          "-g",
          "1",
          "-movflags",
          "+faststart",
          path,
        ],
        { input },
      );
    }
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
      { codec_type: "video", width: w * z, height: h * z, avg_frame_rate: "2/1" },
    ]);
    const rows = execFileSync(
      "ffmpeg",
      [
        ...options,
        "-i",
        path,
        "-fps_mode",
        "passthrough",
        "-threads",
        "1",
        "-pix_fmt",
        "rgba",
        "-f",
        "framehash",
        "-hash",
        "sha256",
        "-",
      ],
      { encoding: "utf8" },
    )
      .trim()
      .split("\n")
      .filter((line) => !line.startsWith("#"));
    assert.equal(rows.length, png.length);
    for (const [i, line] of rows.entries()) {
      const fields = line.split(",").map((field) => field.trim());
      assert.deepEqual(fields.slice(0, 5).map(Number), [0, i, i, 1, w * h * z * z * 4]);
      assert.equal(fields[5], createHash("sha256").update(readPng(png[i]).pixels).digest("hex"));
    }
    console.log(view, rows.length, "lossless frames");
  }
