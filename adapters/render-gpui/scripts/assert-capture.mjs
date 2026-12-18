#!/usr/bin/env node
// Pixel assertion runner for official-renderer captures. Assertion JSON uses
// capture-pixel coordinates and `#rrggbb` colors; channel tolerance defaults to 2.

import fs from "node:fs";
import { pixelAt, readPng } from "./png.mjs";

export function assertCapture(imagePath, assertionPath) {
  const png = readPng(imagePath);
  const assertion =
    typeof assertionPath === "string"
      ? JSON.parse(fs.readFileSync(assertionPath, "utf8"))
      : assertionPath;
  const failures = [];
  if (assertion.width && assertion.width !== png.width)
    failures.push(`width expected ${assertion.width}, got ${png.width}`);
  if (assertion.height && assertion.height !== png.height)
    failures.push(`height expected ${assertion.height}, got ${png.height}`);
  for (const [index, sample] of (assertion.samples ?? []).entries()) {
    const actual = pixelAt(png, sample.x, sample.y);
    const expected = parseHex(sample.rgb);
    const tolerance = sample.tolerance ?? 2;
    const delta = actual.map((channel, channelIndex) => Math.abs(channel - expected[channelIndex]));
    if (delta.some((value) => value > tolerance)) {
      failures.push(
        `sample ${index} at ${sample.x},${sample.y}: expected ${sample.rgb}, got #${actual.map((v) => v.toString(16).padStart(2, "0")).join("")}, delta ${delta.join(",")}`,
      );
    }
  }
  for (const [index, region] of (assertion.regions ?? []).entries()) {
    const expected = parseHex(region.rgb);
    const tolerance = region.tolerance ?? 2;
    let checked = 0;
    for (let y = region.y; y < region.y + region.height; y += 1) {
      for (let x = region.x; x < region.x + region.width; x += 1) {
        const actual = pixelAt(png, x, y);
        const delta = actual.map((channel, channelIndex) =>
          Math.abs(channel - expected[channelIndex]),
        );
        if (delta.some((value) => value > tolerance)) {
          failures.push(
            `region ${index} first mismatch at ${x},${y}: expected ${region.rgb}, got #${actual.map((v) => v.toString(16).padStart(2, "0")).join("")}`,
          );
          y = region.y + region.height;
          break;
        }
        checked += 1;
      }
    }
    if (checked === 0) failures.push(`region ${index} checked zero pixels`);
  }
  return failures;
}

function parseHex(rgb) {
  if (!/^#[0-9a-f]{6}$/.test(rgb))
    throw new Error(`assertion color must be lowercase #rrggbb: ${rgb}`);
  return [1, 3, 5].map((offset) => Number.parseInt(rgb.slice(offset, offset + 2), 16));
}

if (process.argv[1] && process.argv[1].endsWith("assert-capture.mjs")) {
  const [image, assertion] = process.argv.slice(2);
  if (!image || !assertion) {
    console.error("usage: node assert-capture.mjs CAPTURE.png ASSERTION.json");
    process.exit(2);
  }
  const failures = assertCapture(image, assertion);
  if (failures.length) {
    console.error(failures.join("\n"));
    process.exit(1);
  }
  console.log(`capture assertion passed: ${image}`);
}
