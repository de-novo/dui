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
  for (const [index, scan] of (assertion.scans ?? []).entries()) {
    const x0 = Math.max(0, Math.round(scan.x));
    const y0 = Math.max(0, Math.round(scan.y));
    const x1 = Math.min(png.width, Math.round(scan.x + scan.width));
    const y1 = Math.min(png.height, Math.round(scan.y + scan.height));
    if (x1 <= x0 || y1 <= y0) {
      failures.push(`scan ${index} (${scan.label ?? "unnamed"}) checked zero pixels`);
      continue;
    }
    const minChecks = (scan.minMatches ?? []).map((item) => ({
      ...item,
      expected: parseHex(item.rgb),
      tolerance: item.tolerance ?? 6,
      count: 0,
    }));
    const maxChecks = (scan.maxMatches ?? []).map((item) => ({
      ...item,
      expected: parseHex(item.rgb),
      tolerance: item.tolerance ?? 6,
      count: 0,
    }));
    for (let y = y0; y < y1; y += 1) {
      for (let x = x0; x < x1; x += 1) {
        const actual = pixelAt(png, x, y);
        for (const check of minChecks) {
          if (actual.every((c, i) => Math.abs(c - check.expected[i]) <= check.tolerance)) {
            check.count += 1;
          }
        }
        for (const check of maxChecks) {
          if (actual.every((c, i) => Math.abs(c - check.expected[i]) <= check.tolerance)) {
            check.count += 1;
          }
        }
      }
    }
    for (const check of minChecks) {
      if (check.count < check.min) {
        failures.push(
          `scan ${index} (${scan.label ?? "unnamed"}) at ${x0},${y0} ${x1 - x0}x${y1 - y0}: expected >= ${check.min} pixels matching ${check.rgb}, got ${check.count}`,
        );
      }
    }
    for (const check of maxChecks) {
      if (check.count > check.max) {
        failures.push(
          `scan ${index} (${scan.label ?? "unnamed"}) at ${x0},${y0} ${x1 - x0}x${y1 - y0}: expected <= ${check.max} pixels matching ${check.rgb}, got ${check.count}`,
        );
      }
    }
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
