import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { sha } from "./sheets.mts";

const home = import.meta.dirname;
const create = process.argv[2] === "--create";
const index = ["clip\tframe\tstartMs\tsource\trgbaSHA256"];
for (const [w, h] of [
  [390, 844],
  [1440, 920],
])
  for (const scale of [1, 2]) {
    const key = w + "-" + scale,
      clip = key + "x.mp4";
    const file = join(home, clip);
    const names = ["light", "dark"].flatMap((scheme) =>
      ["ordinary-initial", "template-initial", "template-tint", "template-reset"].flatMap(
        (setting) => ["sdk", "gpui"].map((side) => [key, scheme, setting, side].join("-") + ".png"),
      ),
    );
    const paths = names.map((name) => join(home, "captures", name));
    if (create) {
      const input = Buffer.concat(paths.map((n) => readFileSync(n)));
      const dir = mkdtempSync(join(tmpdir(), "dui-tint-frames-"));
      try {
        const stream = join(dir, "frames.pngs");
        writeFileSync(stream, input);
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
            stream,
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
            file,
          ],
          { timeout: 30000, killSignal: "SIGKILL" },
        );
      } finally {
        rmSync(dir, { recursive: true });
      }
    }
    const run = (cmd: string, args: string[]) =>
      execFileSync(cmd, ["-v", "error", ...args], { encoding: "utf8" });
    const probe = run("ffprobe", [
      "-show_entries",
      "stream=codec_type,width,height,avg_frame_rate",
      "-of",
      "json",
      file,
    ]);
    assert.deepEqual(JSON.parse(probe).streams, [
      { codec_type: "video", width: w * scale, height: h * scale, avg_frame_rate: "2/1" },
    ]);
    const frames = run("ffmpeg", [
      "-threads",
      "2",
      "-filter_threads",
      "1",
      "-i",
      file,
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
    ])
      .trimEnd()
      .split("\n")
      .filter((s) => !s.startsWith("#"));
    assert.equal(frames.length, 16);
    for (const [i, line] of frames.entries()) {
      const [stream, dts, pts, duration, bytes, hash] = line.split(",").map((s) => s.trim());
      assert.deepEqual([stream, dts, pts, duration, bytes].map(Number), [
        0,
        i,
        i,
        1,
        w * h * scale * scale * 4,
      ]);
      assert.equal(hash, sha(readPng(paths[i]).pixels));
      index.push([clip, i, i * 500, names[i], hash].join("\t"));
    }
  }
const output = join(home, "frames.tsv");
const text = index.join("\n") + "\n";
if (create) writeFileSync(output, text, { flag: "wx" });
assert.equal(readFileSync(output, "utf8"), text);
console.log("64 original frames verified in four lossless clips");
