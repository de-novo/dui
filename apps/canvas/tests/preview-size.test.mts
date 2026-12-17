import assert from "node:assert/strict";
import { test } from "node:test";
import { createPreviewSizer } from "../src/features/model/previewSize.ts";

test("one measurement batch sizes independent previews without redundant 1:1 writes", () => {
  let deliver: ResizeObserverCallback | undefined;
  const watched = new Set<Element>();
  const observe = createPreviewSizer((callback) => {
    deliver = callback;
    return { observe: (frame) => watched.add(frame), unobserve: (frame) => watched.delete(frame) };
  });
  function preview() {
    const writes: string[] = [];
    let current = "";
    const style = {
      get transform() {
        return current;
      },
      set transform(value: string) {
        writes.push(value);
        current = value;
      },
    };
    return { frame: {} as Element, content: { style } as HTMLElement, writes };
  }
  const a = preview(),
    b = preview();
  const endA = observe(a.frame, a.content, 390);
  const endB = observe(b.frame, b.content, 1440);
  function measure(width: number) {
    const batch = [a, b].map(
      ({ frame }) => ({ target: frame, contentRect: { width } }) as ResizeObserverEntry,
    );
    assert.ok(deliver);
    deliver(batch, {} as ResizeObserver);
  }
  assert.equal(watched.size, 2);
  measure(720);
  measure(720);
  assert.deepEqual(a.writes, []);
  assert.deepEqual(b.writes, ["scale(0.5)"]);
  endB();
  measure(195);
  measure(0);
  measure(390);
  assert.deepEqual(a.writes, ["scale(0.5)", ""]);
  assert.deepEqual(b.writes, ["scale(0.5)"]);
  endA();
  const reset = observe(b.frame, b.content, 390);
  measure(390);
  assert.equal(b.content.style.transform, "");
  reset();
  assert.equal(watched.size, 0);
});
