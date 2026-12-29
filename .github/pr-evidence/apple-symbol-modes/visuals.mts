// Keep original PNGs for every comparison, plus a lossless sequence of each
// SDK and GPUI pair. No overlays, scaling or interpolated frames.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { digest } from "./check.mts";
import { recorded, screens } from "./records.mts";
const home = import.meta.dirname;
const raw = process.argv[2];
const archive = join(home, "visuals");
const rows = recorded();
const lines = readFileSync(join(home, "scores.tsv"), "utf8").trimEnd().split("\n").slice(1);
const expected = new Map(
  lines.map((line) => {
    const [id, sdk, gpui] = line.split("\t");
    return [id, { sdk, gpui }] as const;
  }),
);
assert.deepEqual(
  [...expected.keys()],
  rows.map((r) => r.id),
);
const frames = ["clip\tframe\tstartMs\tfile\tdecodedRGBA"];
for (const [w, h] of screens)
  for (const scale of [1, 2]) {
    const size = w + "x" + h;
    const dir = join(archive, size);
    if (raw) for (const side of ["sdk", "gpui"]) mkdirSync(join(dir, side), { recursive: true });
    const names: string[] = [];
    const hashes: string[] = [];
    for (const row of rows.filter((r) => r.width === w && r.scale === scale)) {
      for (const side of ["sdk", "gpui"] as const) {
        const name = join(size, side, row.id + ".png");
        if (raw)
          copyFileSync(
            join(raw, row.id + (side === "sdk" ? "-sdk" : "") + ".png"),
            join(archive, name),
          );
        const p = readPng(join(archive, name));
        assert.deepEqual([p.width, p.height, p.channels], [w * scale, h * scale, 4]);
        const hash = digest(p);
        assert.equal(hash, expected.get(row.id)?.[side], name);
        names.push(name);
        hashes.push(hash);
      }
    }
    assert.equal(names.length, 56);
    const clip = join(size, scale + "x.mp4");
    const path = join(archive, clip);
    if (raw) {
      const input = Buffer.concat(names.map((n) => readFileSync(join(archive, n))));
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
          "4",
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
      { codec_type: "video", width: w * scale, height: h * scale, avg_frame_rate: "4/1" },
    ]);
    const decoded = execFileSync(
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
    )
      .trimEnd()
      .split("\n")
      .filter((s) => !s.startsWith("#"));
    assert.equal(decoded.length, names.length);
    decoded.forEach((s, i) => {
      const [stream, dts, pts, duration, bytes, hash] = s.split(",").map((v) => v.trim());
      assert.deepEqual([stream, dts, pts, duration, bytes].map(Number), [
        0,
        i,
        i,
        1,
        w * h * scale * scale * 4,
      ]);
      assert.equal(hash, hashes[i]);
      frames.push([clip, i, i * 250, names[i], hash].join("\t"));
    });
  }
const index = join(archive, "frames.tsv");
const text = frames.join("\n") + "\n";
if (raw) writeFileSync(index, text, { flag: "wx" });
assert.equal(readFileSync(index, "utf8"), text);
console.log("Verified", frames.length - 1, "PNG and decoded clip frame pairs");
