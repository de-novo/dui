import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { tmpdir } from "node:os";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { createHash } from "node:crypto";
const sha = (data: Uint8Array) => createHash("sha256").update(data).digest("hex");

const home = import.meta.dirname;
const raw = process.argv[2];
const create = !!raw;
const expected = new Map(
  readFileSync(join(home, "scores.tsv"), "utf8")
    .trimEnd()
    .split("\n")
    .slice(1)
    .map((line) => {
      const [name, sdk, gpui, removed] = line.split("\t");
      return [name, { sdk, gpui, removed }] as const;
    }),
);
const index = ["clip\tframe\tstartMs\tsource\trgbaSHA256"];
for (const [w, h] of [
  [390, 844],
  [1440, 920],
])
  for (const scale of [1, 2]) {
    const key = w + "x" + h + "-" + scale,
      clip = key + "x.mp4";
    const file = join(home, clip);
    const names = [];
    if (raw) mkdirSync(join(home, "visuals"), { recursive: true });
    for (const [series, variant] of [
      ["geometric", "medium"],
      ["variant", "rectangle"],
      ["variant", "none"],
      ["flat", "flat"],
      ["flat", "reset"],
      ["thermometer", "draw"],
      ["dial", "color"],
      ["dial", "reset"],
      ["template", "original"],
      ["value", "some"],
      ["button", "regular"],
    ]) {
      const name = [series, w, scale, 0, variant].join("-");
      const pair = expected.get(name);
      assert.ok(pair);
      for (const [suffix, digest] of [
        ["-sdk", pair.sdk],
        ["-removed", pair.removed],
        ["", pair.gpui],
      ]) {
        const png = name + suffix + ".png",
          path = "visuals/" + png;
        if (raw) copyFileSync(join(raw, key, png), join(home, path));
        assert.equal(sha(readPng(join(home, path)).pixels), digest);
        names.push(path);
      }
    }
    const paths = names.map((n) => join(home, n));
    if (create) {
      const input = Buffer.concat(paths.map((n) => readFileSync(n)));
      const dir = mkdtempSync(join(tmpdir(), "dui-symbol-frames-"));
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
    assert.equal(frames.length, names.length);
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
console.log("132 original frames verified in four lossless clips");
