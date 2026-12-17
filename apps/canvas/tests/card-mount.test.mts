import assert from "node:assert/strict";
import { test } from "node:test";
import { createMountQueue } from "../src/features/model/cardMount.ts";

function fixture(cost = 0) {
  const frames = new Map<number, () => void>();
  const drawn: number[] = [];
  let seq = 0;
  let elapsed = 0;
  const { enqueue, interact } = createMountQueue(
    (fn) => {
      frames.set(++seq, fn);
      return seq;
    },
    (id) => frames.delete(id),
    () => elapsed + drawn.length * cost,
  );
  return {
    add: (id: number) =>
      enqueue(() => {
        drawn.push(id);
      }),
    interact,
    advance(ms = 0) {
      elapsed += ms;
      assert.equal(frames.size, 1);
      const [id, fn] = [...frames][0];
      frames.delete(id);
      fn();
    },
    drawn,
    frames,
  };
}

test("mount the first previews synchronously and drain the rest without dropping content", () => {
  const q = fixture();
  for (let i = 0; i < 1000; i++) q.add(i);
  assert.equal(q.drawn.length, 16);
  for (let i = 0; i < 62; i++) q.advance();
  assert.deepEqual(
    q.drawn,
    Array.from({ length: 1000 }, (_, i) => i),
  );
  assert.equal(q.frames.size, 0);
});

test("slow draws yield and a replaced or unmounted preview cannot write later", () => {
  const q = fixture(5);
  for (let i = 0; i < 16; i++) q.add(i);
  const cancel = q.add(16);
  q.add(17);
  const last = q.add(18);
  cancel?.();
  q.advance();
  assert.equal(q.drawn.length, 17);
  assert.equal(q.drawn.at(-1), 17);
  last?.();
  assert.equal(q.frames.size, 0);
});

test("continued map interaction leaves room for input and does not starve previews", () => {
  const q = fixture();
  for (let i = 0; i < 64; i++) q.add(i);
  for (let i = 0; i < 8; i++) {
    q.interact();
    q.advance(17);
    assert.equal(q.drawn.length, 17 + i);
  }
  q.advance(110);
  assert.equal(q.drawn.length, 40);
  q.advance();
  q.advance();
  assert.deepEqual(
    q.drawn,
    Array.from({ length: 64 }, (_, i) => i),
  );
  assert.equal(q.frames.size, 0);
});
