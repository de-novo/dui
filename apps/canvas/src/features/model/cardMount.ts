// Share a frame budget across newly mounted previews. Existing previews and
// interactive selections update synchronously in ApproximateModelFrame.
export function createMountQueue(
  schedule: (callback: () => void) => number,
  cancel: (handle: number) => void,
  now: () => number,
) {
  const pending = new Set<() => void>();
  let frame: number | undefined;
  let remaining = 16;

  function flush() {
    frame = undefined;
    remaining = 16;
    const start = now();
    for (const draw of pending) {
      pending.delete(draw);
      remaining--;
      draw();
      if (remaining === 0 || now() - start >= 4) break;
    }
    if (pending.size) frame = schedule(flush);
  }

  return (draw: () => void) => {
    if (frame === undefined) frame = schedule(flush);
    if (remaining > 0 && pending.size === 0) {
      remaining--;
      draw();
      return;
    }
    pending.add(draw);
    return () => {
      if (pending.delete(draw) && !pending.size && frame !== undefined) {
        cancel(frame);
        frame = undefined;
        remaining = 16;
      }
    };
  };
}

export const mountPreview = createMountQueue(
  (callback) => requestAnimationFrame(callback),
  (handle) => cancelAnimationFrame(handle),
  () => performance.now(),
);
