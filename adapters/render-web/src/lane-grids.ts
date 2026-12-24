/**
 * `gridAutoFlow: row-lanes` and `column-lanes`, which CSS has no word for: a grid whose items
 * stack in lanes without tracks across them.
 *
 * The renderer lays such a grid out with `row` or `column` flow and marks it with
 * `data-dui-lanes` (`down` or `along`). This pass keeps every item at its own length along the
 * lanes, reads the lanes the browser sized (the resolved `grid-template-columns` or
 * `grid-template-rows`) and the gap between them, then moves each item that sits in one lane
 * to the lane that ends first, the earlier one of two that end alike, one gap behind the item
 * before it. An item across several lanes keeps its lanes and starts behind the longest of
 * them. The items are placed absolutely in the grid's padding box, and a grid of automatic
 * length along the lanes gets the length of its longest lane as its least length.
 *
 * It runs after every style pass, which writes the elements' styles anew.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function stackLaneGrids(root: ParentNode): void {
  const px = (text: string): number => {
    const amount = Number.parseFloat(text);
    return Number.isFinite(amount) ? amount : 0;
  };
  type Item = {
    element: HTMLElement;
    // The border box in the grid's content box, along (`start`) and across (`cross`) the lanes.
    start: number;
    cross: number;
    size: [width: number, height: number];
    margins: [before: number, after: number];
    marginLeftTop: [left: number, top: number];
    lanes: [first: number, end: number];
  };
  type Frame = {
    down: boolean;
    backwards: boolean;
    offsets: number[];
    lanes: number;
    box: DOMRect;
    edges: { left: number; top: number };
    contentWidth: number;
  };
  // The items as the browser placed them, with the lanes each one is in.
  const measure = (grid: HTMLElement, frame: Frame): Item[] => {
    const { down, backwards, offsets, box, edges, contentWidth } = frame;
    const items: Item[] = [];
    for (const child of grid.children) {
      if (!(child instanceof HTMLElement)) continue;
      const style = getComputedStyle(child);
      if (style.display === "none" || style.position === "absolute" || style.position === "fixed")
        continue;
      const rect = child.getBoundingClientRect();
      const x = rect.left - box.left - edges.left;
      const y = rect.top - box.top - edges.top;
      // Across the lanes, counted from where the lanes start.
      const cross = down ? (backwards ? contentWidth - x - rect.width : x) : y;
      const crossMargin = down
        ? px(backwards ? style.marginRight : style.marginLeft)
        : px(style.marginTop);
      const crossLength = down ? rect.width : rect.height;
      const placed = (
        down ? [style.gridColumnStart, style.gridColumnEnd] : [style.gridRowStart, style.gridRowEnd]
      ).some((line) => line !== "auto");
      const marginStart = cross - crossMargin;
      let first = 0;
      offsets.forEach((offset, lane) => {
        if (offset <= marginStart + 0.5) first = lane;
      });
      let end = first + 1;
      if (placed)
        end = Math.max(end, offsets.filter((offset) => offset < cross + crossLength - 0.5).length);
      items.push({
        element: child,
        start: down ? y : x,
        cross,
        size: [rect.width, rect.height],
        margins: down
          ? [px(style.marginTop), px(style.marginBottom)]
          : [px(style.marginLeft), px(style.marginRight)],
        marginLeftTop: [px(style.marginLeft), px(style.marginTop)],
        lanes: [first, Math.min(end, frame.lanes)],
      });
    }
    return items;
  };
  // Moves every item to its lane and along it; returns the length of the longest lane.
  const stack = (items: Item[], offsets: number[], gap: number, down: boolean): number => {
    const next = offsets.map(() => 0);
    let length = 0;
    for (const item of items) {
      let [first, end] = item.lanes;
      if (end - first === 1) {
        const lane = next.reduce((best, value, index) => (value < next[best] ? index : best), 0);
        item.cross += offsets[lane] - offsets[first];
        [first, end] = [lane, lane + 1];
      }
      const from = Math.max(...next.slice(first, end)) + item.margins[0];
      item.start = from;
      const finish = from + (down ? item.size[1] : item.size[0]) + item.margins[1];
      next.fill(finish + gap, first, end);
      length = Math.max(length, finish);
    }
    return length;
  };
  const stackGrid = (grid: HTMLElement): void => {
    const down = grid.dataset.duiLanes === "down";
    // Without tracks across the lanes there is nothing for an item to stretch to.
    for (const child of grid.children)
      if (child instanceof HTMLElement) child.style[down ? "alignSelf" : "justifySelf"] = "start";
    const computed = getComputedStyle(grid);
    const backwards = computed.direction === "rtl";
    const sizes = (down ? computed.gridTemplateColumns : computed.gridTemplateRows)
      .split(/\s+/)
      .filter((part) => part.endsWith("px"))
      .map(px);
    if (!sizes.length) return;
    const gapAcross = px(down ? computed.columnGap : computed.rowGap);
    const gap = px(down ? computed.rowGap : computed.columnGap);
    const offsets = sizes.map((_, lane) =>
      sizes.slice(0, lane).reduce((sum, size) => sum + size + gapAcross, 0),
    );
    const box = grid.getBoundingClientRect();
    const edges = {
      left: px(computed.borderLeftWidth) + px(computed.paddingLeft),
      top: px(computed.borderTopWidth) + px(computed.paddingTop),
      right: px(computed.borderRightWidth) + px(computed.paddingRight),
      bottom: px(computed.borderBottomWidth) + px(computed.paddingBottom),
    };
    const contentWidth = box.width - edges.left - edges.right;
    const items = measure(grid, {
      down,
      backwards,
      offsets,
      lanes: sizes.length,
      box,
      edges,
      contentWidth,
    });
    const length = stack(items, offsets, gap, down);
    const room = Math.max(contentWidth, length);
    if (computed.position === "static") grid.style.position = "relative";
    for (const item of items) {
      const [width, height] = item.size;
      const x = down
        ? backwards
          ? contentWidth - item.cross - width
          : item.cross
        : backwards
          ? room - item.start - width
          : item.start;
      const y = down ? item.start : item.cross;
      const style = item.element.style;
      style.position = "absolute";
      style.boxSizing = "border-box";
      style.width = `${width}px`;
      style.height = `${height}px`;
      style.left = `${px(computed.paddingLeft) + x - item.marginLeftTop[0]}px`;
      style.top = `${px(computed.paddingTop) + y - item.marginLeftTop[1]}px`;
    }
    const borderBox = computed.boxSizing === "border-box";
    if (down && !grid.style.height && !grid.style.minHeight)
      grid.style.minHeight = `${length + (borderBox ? edges.top + edges.bottom : 0)}px`;
    if (!down && !grid.style.width && !grid.style.minWidth)
      grid.style.minWidth = `${length + (borderBox ? edges.left + edges.right : 0)}px`;
  };
  for (const grid of root.querySelectorAll<HTMLElement>("[data-dui-lanes]")) stackGrid(grid);
}
