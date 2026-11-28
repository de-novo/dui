// Browser-assisted paint. All element rectangles have already been predicted.
export async function paintProjection({ model, boxes, site }) {
  const props = [
    "background",
    "background-color",
    "background-image",
    "background-size",
    "background-position",
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-radius",
    "border-color",
    "box-shadow",
    "color",
    "color-scheme",
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "line-height",
    "letter-spacing",
    "text-align",
    "text-transform",
    "white-space",
    "object-fit",
    "opacity",
    "backdrop-filter",
    "z-index",
    "overflow",
    "overflow-x",
    "overflow-y",
    "scrollbar-width",
    "text-decoration",
  ];
  document.body.style.margin = "0";
  // CSS absolute child offsets are relative to the parent's padding edge.
  function visit(node, parent, origin) {
    const box = boxes[node.id];
    if (!box || node.css.display === "none") return;
    const css = node.css;
    const plainText = node.children?.length === 1 && node.children[0].tag === "#text";
    const select = node.tag === "select";
    const nativeButton = node.tag === "button" && plainText;
    const el = document.createElement(
      select ? "select" : nativeButton ? "button" : node.tag === "img" ? "img" : "div",
    );
    for (const k of props) if (css[k]) el.style.setProperty(k, css[k]);
    Object.assign(el.style, {
      position: "absolute",
      left: box[0] - origin[0] + "px",
      top: box[1] - origin[1] + "px",
      width: box[2] + "px",
      height: box[3] + "px",
      boxSizing: "border-box",
      margin: "0",
      pointerEvents: "none",
    });
    parent.append(el);
    if (node.tag === "#text") {
      el.textContent = node.text;
      if (box[3] <= parseFloat(css["line-height"]) + 0.01 && css["white-space"] === "normal")
        el.style.whiteSpace = "nowrap";
      return;
    }
    if (node.tag === "img" && node.attrs?.src) {
      el.src = new URL(node.attrs.src, site);
      return;
    }
    if (select || plainText) {
      for (const side of ["left", "right", "top", "bottom"]) {
        const key = "padding-" + side;
        if (css[key]) el.style.setProperty(key, css[key]);
      }
      if (select) {
        for (const option of node.options ?? [{ text: node.children?.[0]?.text ?? "" }]) {
          el.add(new Option(option.text, option.value, option.selected, option.selected));
        }
        return;
      }
      el.textContent = node.children[0].text;
      const lineBox = boxes[node.children[0].id];
      if (
        lineBox &&
        css["white-space"] === "normal" &&
        lineBox[3] <= parseFloat(css["line-height"]) + 0.01
      )
        el.style.whiteSpace = "nowrap";
      // Rasterize direct text in the source content box. The browser supplies line
      // breaking, baseline and glyph paint, never the outer control/element box.
      if (css.display?.includes("flex")) {
        el.style.display = "flex";
        for (const prop of ["flex-direction", "align-items", "justify-content"])
          if (css[prop]) el.style.setProperty(prop, css[prop]);
      }
      return;
    }
    const originX = box[0] + (parseFloat(css["border-left-width"]) || 0);
    const originY = box[1] + (parseFloat(css["border-top-width"]) || 0);
    for (const child of node.children ?? []) visit(child, el, [originX, originY]);
  }
  visit(model.tree, document.body, [0, 0]);
  await Promise.all([...document.images].map((image) => image.decode().catch(() => {})));
  await document.fonts.ready;
}
