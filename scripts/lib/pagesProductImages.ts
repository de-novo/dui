// The published archive ships no image files. The viewer names each image as missing.
export function projectArchiveImages(model: { components: unknown[]; diagnostics?: unknown[] }) {
  function visit(value: unknown) {
    if (!value || typeof value !== "object") return;
    const node = value as {
      kind?: string;
      tag?: string;
      location?: unknown;
      props?: Record<string, unknown>;
    };
    if (
      node.kind === "element" &&
      node.tag === "img" &&
      node.props &&
      Object.hasOwn(node.props, "assetSrc")
    ) {
      delete node.props.assetSrc;
      (model.diagnostics ??= []).push({
        code: "archive-image-unavailable",
        message: "Image unavailable because this archive does not ship the asset.",
        location: node.location,
      });
    }
    for (const child of Object.values(value)) visit(child);
  }
  visit(model.components);
}
