/**
 * `letterSpacingEdges: trim`, which CSS has no word for: the letter spacing after the last
 * letter of a line does not count, so lines break, align and take their width by n - 1
 * spacings (Android). CSS keeps it after every letter (CSS Text 3 §8.2).
 *
 * The renderer writes the inherited keyword as `--dui-letter-spacing-edges`. This pass gives
 * the own text of every trimmed element an inner block whose inline end margin is minus the
 * letter spacing: each line then has the room of its trailing spacing, ends that far past
 * the box when aligned to the end, and the block's widest line counts that much less. An
 * element whose own text lies beside element children, or that is not a block container,
 * keeps its text and is reported with `letterSpacingEdges` in `data-dui-unresolved`.
 *
 * It runs after every style pass and updates or removes the block it added before.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function trimLetterSpacingEdges(root: HTMLElement): void {
  const marker = "data-dui-trimmed-edges";
  const report = (element: HTMLElement) => {
    const parts = (element.dataset.duiUnresolved ?? "").split(" ").filter(Boolean);
    if (!parts.includes("letterSpacingEdges")) parts.push("letterSpacingEdges");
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
  const declared = "[data-dui-letter-spacing-edges]";
  const elements = [
    root,
    ...root.querySelectorAll<HTMLElement>(`${declared}, ${declared} *, :has(> [${marker}])`),
  ].filter((element) => !element.hasAttribute(marker));
  for (const element of elements) {
    const computed = getComputedStyle(element);
    const spacing = Number.parseFloat(computed.letterSpacing);
    const trim = computed.getPropertyValue("--dui-letter-spacing-edges").trim() === "trim";
    const inner = element.querySelector<HTMLElement>(`:scope > [${marker}]`);
    if (!trim || !Number.isFinite(spacing) || spacing === 0) {
      unwrap(element);
      continue;
    }
    if (!inner && !ownText(element)) continue;
    const children = [...element.childNodes].filter((node) => node !== inner);
    const beside = children.some((node) => node.nodeType === Node.ELEMENT_NODE);
    const inline = ["inline", "contents", "none"].includes(computed.display);
    if (beside || inline) {
      unwrap(element);
      report(element);
      continue;
    }
    const block = inner ?? document.createElement("span");
    if (!inner) {
      block.setAttribute(marker, "");
      block.style.display = "block";
      block.append(...children);
      element.append(block);
    }
    block.style.marginInlineEnd = `${-spacing}px`;
  }
}
