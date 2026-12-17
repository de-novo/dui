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
  let interactiveUntil = 0;

  // Charge a smaller batch during input. Even sustained movement must make
  // progress, and the selected preview bypasses this queue entirely.
  function interact() {
    if (pending.size) interactiveUntil = now() + 100;
  }

  function flush() {
    frame = undefined;
    const start = now();
    remaining = start < interactiveUntil ? 1 : 16;
    for (const draw of pending) {
      pending.delete(draw);
      remaining--;
      draw();
      if (remaining === 0 || now() - start >= 4) break;
    }
    if (pending.size) frame = schedule(flush);
  }

  function enqueue(draw: () => void) {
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
  }
  return { enqueue, interact };
}

export const { enqueue: mountPreview, interact: prioritizeMapInput } = createMountQueue(
  (callback) => requestAnimationFrame(callback),
  (handle) => cancelAnimationFrame(handle),
  () => performance.now(),
);
