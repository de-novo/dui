/**
 * `lensMagnification`, which CSS has no word for: the row of a scroller whose center lies at
 * the center of the viewport is drawn enlarged by that factor, around the point the rows are
 * seen from (Flutter `ListWheelScrollView.magnification`, dui-layout `wheel`). That point is
 * the viewport's center, moved by `wheelOffAxis` times its size across the scroll axis.
 *
 * The renderer writes the factor as `data-dui-lens-magnification` on a scroller that is not
 * curved into a wheel. This pass gives the row under the lens a scale about that point. A
 * lens across two rows, one with no row under it, and a row with a transform of its own are
 * reported with `lensMagnification` in `data-dui-unresolved`.
 *
 * Every style pass writes the rows' styles again, so this pass starts from them each time.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function magnifyLensRows(root: HTMLElement): void {
  const report = (element: HTMLElement) => {
    const parts = (element.dataset.duiUnresolved ?? "").split(" ").filter(Boolean);
    if (!parts.includes("lensMagnification")) parts.push("lensMagnification");
    element.dataset.duiUnresolved = parts.join(" ");
  };
  for (const box of root.querySelectorAll<HTMLElement>("[data-dui-lens-magnification]")) {
    const factor = Number(box.dataset.duiLensMagnification);
    const style = getComputedStyle(box);
    const scrolls = (overflow: string) => /auto|scroll/.test(overflow);
    if (!(factor > 0) || factor === 1) continue;
    if (!scrolls(style.overflowX) && !scrolls(style.overflowY)) continue;
    const across = scrolls(style.overflowX) && !scrolls(style.overflowY);
    const offAxis = Number(box.dataset.duiWheelOffAxis ?? 0) || 0;
    const frame = box.getBoundingClientRect();
    const [left, top] = [frame.left + box.clientLeft, frame.top + box.clientTop];
    const [width, height] = [box.clientWidth, box.clientHeight];
    const center = across
      ? { x: left + width / 2, y: top + height * (0.5 - offAxis) }
      : { x: left + width * (0.5 - offAxis), y: top + height / 2 };
    let found = false;
    let problem = false;
    for (const row of box.children) {
      if (!(row instanceof HTMLElement)) continue;
      const rect = row.getBoundingClientRect();
      const [middle, start, length] = across
        ? [rect.left + rect.width / 2 - center.x, rect.left - center.x, rect.width]
        : [rect.top + rect.height / 2 - center.y, rect.top - center.y, rect.height];
      if (start > 0 || start + length <= 0) continue;
      found = true;
      if (Math.abs(middle) > 0.5 || getComputedStyle(row).transform !== "none") {
        problem = true;
        continue;
      }
      const from = across
        ? { x: rect.left + rect.width / 2, y: center.y }
        : { x: center.x, y: rect.top + rect.height / 2 };
      row.style.transformOrigin = `${from.x - rect.left}px ${from.y - rect.top}px`;
      row.style.transform = `scale(${factor})`;
    }
    if (!found || problem) report(box);
  }
}
