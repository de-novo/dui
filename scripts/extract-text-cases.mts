#!/usr/bin/env node
// Extract unique rendered own-text measurement cases from Chrome oracle dumps.
// Usage:
//   node scripts/extract-text-cases.mts --out cases.json oracle-a.json oracle-b.json ...
import { readFileSync, writeFileSync } from "node:fs";
import { basename } from "node:path";

type Json = Record<string, any>;

function px(value: unknown): number | null {
  const match = /^(-?[\d.]+)px$/.exec(String(value ?? ""));
  return match ? Number(match[1]) : null;
}

function weight(value: unknown): number {
  if (value === "bold") return 700;
  if (value === "lighter") return 300;
  if (value === "bolder") return 700;
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : 400;
}

function main(): void {
  const args = process.argv.slice(2);
  const outIndex = args.indexOf("--out");
  if (outIndex < 0 || !args[outIndex + 1]) {
    console.error("usage: node scripts/extract-text-cases.mts --out cases.json oracle.json...");
    process.exit(2);
  }
  const out = args[outIndex + 1];
  const inputs = args.filter((_, index) => index !== outIndex && index !== outIndex + 1);
  const cases = new Map<string, Json>();
  for (const input of inputs) {
    const oracle = JSON.parse(readFileSync(input, "utf8")) as Json;
    const label = basename(input, ".json");
    for (const element of oracle.elements ?? []) {
      const text = String(element.text?.own ?? "")
        .replace(/\s+/g, " ")
        .trim();
      if (!element.rendered || !text) continue;
      const computed = element.computed ?? {};
      const fontSize = px(computed.fontSize);
      if (fontSize === null) continue;
      const lineHeightPx = px(computed.lineHeight);
      const item = {
        text,
        fontFamily: String(computed.fontFamily ?? "sans-serif"),
        fontSize,
        fontWeight: weight(computed.fontWeight),
        fontStyle: String(computed.fontStyle ?? "normal"),
        letterSpacing: px(computed.letterSpacing) ?? 0,
        lineHeight: computed.lineHeight === "normal" ? "normal" : lineHeightPx,
        whiteSpace: String(computed.whiteSpace ?? "normal"),
        sources: [] as string[],
      };
      const key = JSON.stringify({ ...item, sources: undefined });
      const existing = cases.get(key);
      if (existing) existing.sources.push(label);
      else cases.set(key, { id: `case-${cases.size}`, ...item, sources: [label] });
    }
  }
  writeFileSync(out, JSON.stringify([...cases.values()], null, 2) + "\n");
  console.error(`text cases: ${cases.size}`);
}

main();
