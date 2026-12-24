import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";

// Only the two repository-owned illustrations are eligible. Never resolve an
// asset name or source URL supplied by a model as a filesystem path.
function readImage(file: string | URL) {
  const fd = fs.openSync(
    file,
    fs.constants.O_RDONLY | fs.constants.O_NOFOLLOW | fs.constants.O_NONBLOCK,
  );
  try {
    const stat = fs.fstatSync(fd);
    if (!stat.isFile() || stat.nlink !== 1 || stat.size < 1 || stat.size > 64 * 1024)
      throw Error("Invalid product illustration file");
    const data = Buffer.alloc(stat.size);
    if (fs.readSync(fd, data, 0, data.length, 0) !== data.length)
      throw Error("Incomplete product illustration");
    return data;
  } finally {
    fs.closeSync(fd);
  }
}

function approvedProducts() {
  const approved = new Map(
    ["tea.svg", "rice.svg"].map((name) => {
      const data = readImage(
        new URL("../../examples/locale-products/public/" + name, import.meta.url),
      );
      const asset = "asset-" + createHash("sha256").update(data).digest("hex") + ".svg";
      return ["/" + name, { asset, data }] as const;
    }),
  );
  return approved;
}

// CLI archives can contain private image bytes. Only the product export also
// verifies and ships the reviewed siblings in stageProductImages.
export function projectArchiveImages(
  model: { components: unknown[]; diagnostics?: unknown[] },
  products = false,
) {
  const approved = products ? approvedProducts() : undefined;
  function visit(value: unknown) {
    if (!value || typeof value !== "object") return;
    const node = value as {
      kind?: string;
      tag?: string;
      location?: unknown;
      props?: Record<string, { kind?: string; value?: string }>;
    };
    if (
      node.kind === "element" &&
      node.tag === "img" &&
      node.props &&
      Object.hasOwn(node.props, "assetSrc")
    ) {
      const { src, assetSrc } = node.props;
      const image = src?.kind === "literal" && src.value ? approved?.get(src.value) : undefined;
      if (image) {
        if (assetSrc?.kind !== "literal" || assetSrc.value !== image.asset)
          throw Error("Conflicting approved image reference");
      } else {
        delete node.props.assetSrc;
        (model.diagnostics ??= []).push({
          code: "archive-image-unavailable",
          message: "Image unavailable because this archive does not ship the asset.",
          location: node.location,
        });
      }
    }
    for (const child of Object.values(value)) visit(child);
  }
  visit(model.components);
}

export function stageProductImages(runDir: string, dest: string) {
  const approved = approvedProducts();
  for (const file of ["expanded-model.json", "expanded-model-1440x920.json"]) {
    const seen = new Set<string>();
    JSON.parse(fs.readFileSync(path.join(dest, file), "utf8"), function (key, value) {
      if (key === "props" && value && Object.hasOwn(value, "assetSrc")) {
        const src = value.src;
        const expected = approved.get(src?.value);
        if (
          this.kind !== "element" ||
          this.tag !== "img" ||
          src?.kind !== "literal" ||
          !expected ||
          value.assetSrc?.kind !== "literal" ||
          value.assetSrc.value !== expected.asset
        )
          throw Error("Unexpected product image reference in " + file);
        seen.add(expected.asset);
      }
      return value;
    });
    if (seen.size !== approved.size) throw Error("Missing product image reference in " + file);
  }
  for (const { asset, data } of approved.values()) {
    if (!readImage(path.join(runDir, asset)).equals(data))
      throw Error("Product illustration digest mismatch");
    if (fs.lstatSync(path.join(dest, asset), { throwIfNoEntry: false }))
      throw Error("Product image destination already exists");
  }
  for (const { asset, data } of approved.values())
    fs.writeFileSync(path.join(dest, asset), data, { flag: "wx" });
}
