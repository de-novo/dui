// Observe the containing frame, never the transformed content. Map zoom is an
// ancestor transform and must not change the preview's logical viewport.
export function createPreviewSizer(
  create: (receive: ResizeObserverCallback) => Pick<ResizeObserver, "observe" | "unobserve">,
) {
  const frames = new WeakMap<Element, { content: HTMLElement; logicalWidth: number }>();
  const observer = create((entries) => {
    for (const { target, contentRect } of entries) {
      const preview = frames.get(target);
      if (!preview) continue;
      const { content, logicalWidth } = preview;
      const width = contentRect.width;
      const transform = width > 0 && width < logicalWidth ? `scale(${width / logicalWidth})` : "";
      if (content.style.transform !== transform) content.style.transform = transform;
    }
  });
  return (frame: Element, content: HTMLElement, logicalWidth: number) => {
    frames.set(frame, { content, logicalWidth });
    observer.observe(frame);
    return () => {
      observer.unobserve(frame);
      frames.delete(frame);
    };
  };
}

let observe: ReturnType<typeof createPreviewSizer> | undefined;

export function observePreviewSize(frame: Element, content: HTMLElement, logicalWidth: number) {
  observe ??= createPreviewSizer((receive) => new ResizeObserver(receive));
  return observe(frame, content, logicalWidth);
}
