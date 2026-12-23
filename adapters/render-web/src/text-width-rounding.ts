/**
 * `textWidthRounding`, which CSS has no word for: the width a text takes is rounded up to a
 * pixel of the screen (`device-pixel`, an AppKit label) or to a whole px (`whole`, an AppKit
 * button), and never past the room it has where it fits in it (dui-layout
 * `text_width_rounding`).
 *
 * The renderer writes the inherited keyword as `--dui-text-width-rounding`. This pass puts
 * the own text of every such element in an inline block, measures that block at its
 * max-content width and gives it that width rounded up, at most the room of the element. An
 * element whose own text lies beside element children keeps its text and is reported with
 * `textWidthRounding` in `data-dui-unresolved`.
 *
 * It runs after every style pass and measures again the block it added before.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function roundTextWidths(root: HTMLElement): void {
  const marker = "data-dui-rounded-text";
  const report = (element: HTMLElement) => {
    const parts = (element.dataset.duiUnresolved ?? "").split(" ").filter(Boolean);
    if (!parts.includes("textWidthRounding")) parts.push("textWidthRounding");
    element.dataset.duiUnresolved = parts.join(" ");
  };
  const unwrap = (element: HTMLElement) => {
    const inner = element.querySelector(`:scope > [${marker}]`);
    if (inner) inner.replaceWith(...inner.childNodes);
  };
  const ownText = (element: HTMLElement) =>
    [...element.childNodes].some(
      (node) => node.nodeType === Node.TEXT_NODE && (node.textContent ?? "").trim() !== "",
    );
  // The elements that declare the property, those that inherit it, and those that hold a
  // block of an earlier pass.
  const declared = "[data-dui-text-width-rounding]";
  const elements = [
    root,
    ...root.querySelectorAll<HTMLElement>(`${declared}, ${declared} *, :has(> [${marker}])`),
  ].filter((element) => !element.hasAttribute(marker));
  for (const element of elements) {
    const rounding = getComputedStyle(element).getPropertyValue("--dui-text-width-rounding");
    const unit = { whole: 1, "device-pixel": 1 / window.devicePixelRatio }[rounding.trim()];
    const inner = element.querySelector<HTMLElement>(`:scope > [${marker}]`);
    if (unit === undefined) {
      unwrap(element);
      continue;
    }
    if (!inner && !ownText(element)) continue;
    const children = [...element.childNodes].filter((node) => node !== inner);
    if (children.some((node) => node.nodeType === Node.ELEMENT_NODE)) {
      unwrap(element);
      report(element);
      continue;
    }
    const block = inner ?? document.createElement("span");
    if (!inner) {
      block.setAttribute(marker, "");
      block.style.display = "inline-block";
      block.style.maxInlineSize = "100%";
      block.append(...children);
      element.append(block);
    }
    block.style.inlineSize = "max-content";
    const vertical = !getComputedStyle(block).writingMode.startsWith("horizontal");
    const rect = block.getBoundingClientRect();
    const width = vertical ? rect.height : rect.width;
    // A sum of advances that is a whole number of units may lie a little above it.
    block.style.inlineSize = `${Math.ceil(width / unit - 1e-3) * unit}px`;
  }
}
