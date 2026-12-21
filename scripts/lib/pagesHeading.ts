// A product name also occurs in the other route's link. Check only the
// heading in the expanded component that GPUI loads for this route.
type Node = {
  kind: string;
  tag?: string;
  children?: Node[];
  parts?: { kind: string; value?: string }[];
};

export type HeadingModel = {
  screens?: { route?: string; component: string }[];
  components?: { id: string; root?: Node }[];
};

export function expandedHeading(model: HeadingModel, route: string) {
  const screen = model.screens?.find((s) => s.route === route);
  if (!screen) return;
  const root = model.components?.find((c) => c.id === screen.component)?.root;
  function heading(node: Node): Node | undefined {
    if (node.kind === "element" && node.tag === "h1") return node;
    for (const child of node.children ?? []) {
      const match = heading(child);
      if (match) return match;
    }
  }
  function text(node: Node): string {
    if (node.kind === "text")
      return (
        node.parts
          ?.filter((p) => p.kind === "literal")
          .map((p) => p.value)
          .join("") ?? ""
      );
    return node.children?.map(text).join("") ?? "";
  }
  const title = root && heading(root);
  return title && text(title);
}
