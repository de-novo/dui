#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { readPng, rgbaPixels, writePng } from "./png.mjs";

const [webPath, gpuiPath, outPath] = process.argv.slice(2);
if (!webPath || !gpuiPath || !outPath) {
  console.error("usage: node make-side-by-side.mjs WEB.png GPUI.png OUT.png");
  process.exit(2);
}
const web = readPng(webPath);
const gpui = readPng(gpuiPath);
const width = web.width + gpui.width + 8;
const height = Math.max(web.height, gpui.height);
const out = Buffer.alloc(width * height * 4, 255);
const blit = (source, x0) => {
  const pixels = rgbaPixels(source);
  for (let y = 0; y < source.height; y += 1) {
    for (let x = 0; x < source.width; x += 1) {
      const from = (y * source.width + x) * 4;
      const to = (y * width + x0 + x) * 4;
      pixels.copy(out, to, from, from + 4);
    }
  }
};
blit(web, 0);
blit(gpui, web.width + 8);
fs.mkdirSync(path.dirname(outPath), { recursive: true });
writePng(outPath, width, height, out);
console.log(JSON.stringify({ output: outPath, width, height }));
