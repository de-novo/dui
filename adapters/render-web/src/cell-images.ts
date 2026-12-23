// The test pictures of the cells (`fixtures/cell-images`), staged as archive assets beside
// the page that draws a cell, as the run archive holds a model's pictures.
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { CELL_IMAGES_DIR } from "./image-values.js";

/** The archived pictures that the image paints of a model name. */
function assetReferences(value: unknown, out: { asset: string; sha256: string }[]): void {
  if (Array.isArray(value)) {
    for (const item of value) assetReferences(item, out);
    return;
  }
  if (!value || typeof value !== "object") return;
  const record = value as Record<string, any>;
  if (record.kind === "image" && record.reference?.kind === "asset")
    out.push({ asset: String(record.reference.asset), sha256: String(record.reference.sha256) });
  for (const item of Object.values(record)) assetReferences(item, out);
}

/** Writes the cell pictures a model names into `dir`; `false` when it names none. */
export function stageCellImageAssets(model: Record<string, any>, dir: string): boolean {
  const references: { asset: string; sha256: string }[] = [];
  assetReferences(model, references);
  if (!references.length) return false;
  mkdirSync(dir, { recursive: true });
  const bySha = new Map(
    readdirSync(CELL_IMAGES_DIR)
      .filter((file) => file.endsWith(".png"))
      .map((file) => {
        const bytes = readFileSync(join(CELL_IMAGES_DIR, file));
        return [createHash("sha256").update(bytes).digest("hex"), bytes] as const;
      }),
  );
  for (const { asset, sha256 } of references) {
    const bytes = bySha.get(sha256);
    if (!bytes) throw new Error(`no cell picture with sha256 ${sha256}`);
    const target = join(dir, asset);
    if (!existsSync(target)) writeFileSync(target, bytes);
  }
  return true;
}
