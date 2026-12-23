/**
 * `shrinkOrder: last-first`, which CSS has no word for: the items of a row or a column that
 * does not have room for all of them take what they want one after the other, as in a
 * Compose `Row` or `Column` (dui-layout `shrink_order`). Each item takes what it wants of the
 * room those before it leave, down to nothing, and the space after it is part of that room;
 * an item with a `grow` factor wants nothing and gets what the others leave.
 *
 * The renderer marks such an element with `data-dui-shrink-order`. This pass lays its in-flow
 * items out without shrinking, measures what each wants, and where they do not fit gives
 * each the size it gets as its largest, with a smallest of nothing; a space that an item does
 * not get comes off the margin before the next one. A line that scrolls along keeps the room
 * its items want. A box in a vertical writing mode, or with items in another `order`, is
 * reported with `shrinkOrder` in `data-dui-unresolved`.
 *
 * Every style pass writes the items' styles again, so this pass starts from them each time.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function serveItemsInOrder(root: HTMLElement): void {
  const report = (element: HTMLElement) => {
    const parts = (element.dataset.duiUnresolved ?? "").split(" ").filter(Boolean);
    if (!parts.includes("shrinkOrder")) parts.push("shrinkOrder");
    element.dataset.duiUnresolved = parts.join(" ");
  };
  const px = (text: string) => Number.parseFloat(text) || 0;
  const boxes = [root, ...root.querySelectorAll<HTMLElement>("[data-dui-shrink-order]")];
  for (const box of boxes) {
    if (box.dataset.duiShrinkOrder !== "last-first") continue;
    const style = getComputedStyle(box);
    if (!/^(inline-)?flex$/.test(style.display) || style.flexWrap !== "nowrap") continue;
    const across = !style.flexDirection.startsWith("column");
    if (/scroll|auto/.test(across ? style.overflowX : style.overflowY)) continue;
    const items = [...box.children].filter(
      (child): child is HTMLElement =>
        child instanceof HTMLElement &&
        !/absolute|fixed/.test(getComputedStyle(child).position) &&
        getComputedStyle(child).display !== "none",
    );
    if (
      !style.writingMode.startsWith("horizontal") ||
      items.some((item) => getComputedStyle(item).order !== "0")
    ) {
      report(box);
      continue;
    }
    if (items.length === 0) continue;
    for (const item of items) item.style.flexShrink = "0";
    const reversed = style.flexDirection.endsWith("reverse");
    const sides = across ? ["Left", "Right"] : ["Top", "Bottom"];
    const [before, after] = reversed ? [sides[1], sides[0]] : sides;
    const rects = items.map((item) => item.getBoundingClientRect());
    const size = (rect: DOMRect) => (across ? rect.width : rect.height);
    // Where a box starts and ends along the way the items are served.
    const start = (rect: DOMRect) =>
      across ? (reversed ? -rect.right : rect.left) : reversed ? -rect.bottom : rect.top;
    const margin = (item: HTMLElement, side: string) =>
      px(getComputedStyle(item).getPropertyValue(`margin-${side.toLowerCase()}`));
    const wants = items.map((item, index) => {
      const own = { before: margin(item, before), after: margin(item, after) };
      const next = items[index + 1];
      const space = next
        ? start(rects[index + 1]) -
          (start(rects[index]) + size(rects[index])) -
          own.after -
          margin(next, before)
        : 0;
      const grows = px(getComputedStyle(item).flexGrow) > 0;
      return { ...own, size: grows ? 0 : own.before + size(rects[index]) + own.after, space };
    });
    const edges = across
      ? px(style.paddingLeft) + px(style.paddingRight)
      : px(style.paddingTop) + px(style.paddingBottom);
    const room = (across ? box.clientWidth : box.clientHeight) - edges;
    const taken = wants.reduce((sum, item) => sum + item.size + item.space, 0);
    if (taken <= room + 1e-3) continue;
    let left = Math.max(room, 0);
    const take = (wanted: number) => {
      const given = Math.min(wanted, left);
      left -= given;
      return given;
    };
    let lessSpace = 0;
    items.forEach((item, index) => {
      const want = wants[index];
      const gets = { size: take(want.size), space: take(want.space) };
      const own = getComputedStyle(item);
      if (lessSpace > 1e-3)
        item.style.setProperty(`margin-${before.toLowerCase()}`, `${want.before - lessSpace}px`);
      if (want.size - gets.size > 1e-3) {
        const frame =
          own.boxSizing === "border-box"
            ? 0
            : across
              ? px(own.paddingLeft) +
                px(own.paddingRight) +
                px(own.borderLeftWidth) +
                px(own.borderRightWidth)
              : px(own.paddingTop) +
                px(own.paddingBottom) +
                px(own.borderTopWidth) +
                px(own.borderBottomWidth);
        const largest = Math.max(gets.size - want.before - want.after - frame, 0);
        item.style.setProperty(across ? "min-width" : "min-height", "0px");
        item.style.setProperty(across ? "max-width" : "max-height", `${largest}px`);
      }
      lessSpace = want.space - gets.space;
    });
  }
}
