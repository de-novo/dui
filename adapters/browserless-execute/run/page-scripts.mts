// Which scripts of a served page made what is in it. Rust reads the stacks and numbers the served
// scripts. Only this realm can hold an element, or notice that a page writes markup.
import path from "node:path";
import { fileURLToPath } from "node:url";
import { root, servedMode } from "../host/options.mts";
import { window } from "../host/sandbox.mjs";
import { onElementCreated } from "../provenance/elements.mjs";
import type { Frame } from "../provenance/frames.mts";
import { page, putUnits, rules } from "../worker-rules.mts";

const { MODULE, SERVED, PLACE } = page.scripts;
const served = path.join(root, "served") + path.sep;

/** Makes `stack` the one that the client rules read. Returns how many places it names. */
export function readStack(stack: string): number {
  putUnits(served + stack);
  return rules.dui_page_stack(served.length);
}

/** The innermost module and the innermost served script on `stack`, which becomes the one read. */
export function innermostOn(stack: string): { module?: string; frame?: Frame } {
  const count = readStack(stack);
  const places = new Float64Array(rules.memory.buffer, rules.dui_page_places(), count * PLACE);
  const found: { module?: string; frame?: Frame } = {};
  for (let at = 0; at < places.length; at += PLACE) {
    const [kind, start, length, line, column] = places.subarray(at, at + PLACE);
    const name = stack.slice(start, start + length);
    if (kind & MODULE) found.module ??= name;
    if (kind & SERVED) {
      const file = name.startsWith("file:") ? fileURLToPath(name) : name;
      found.frame ??= { file, line, column };
    }
  }
  return found;
}

const makers = new WeakMap<Element, Set<number>>();

/** The numbers of the scripts that created the element or wrote it as text. */
export function drawnBy(element: Element): number[] {
  return [...(makers.get(element) ?? [])];
}

/** Notes that the script with this number made `element`. */
export function noteMaker(element: Element, maker = rules.dui_page_maker()) {
  if (!maker) return;
  const known = makers.get(element);
  if (known) known.add(maker);
  else makers.set(element, new Set([maker]));
}

/** Notes from now on who draws. Markup that a script writes becomes elements without a creating call. */
export function noteDrawing() {
  if (!servedMode) return;
  onElementCreated((element: Element, stack: string) => {
    readStack(stack);
    noteMaker(element);
  });
  const proto = window.Element.prototype;
  // Runs `write`, which puts elements into `parent`, for the script that called it.
  const noted = (parent: Element | null, write: () => void) => {
    readStack(`${new Error().stack}`);
    const maker = rules.dui_page_maker();
    const before = new Set(parent?.children);
    write();
    for (const child of parent?.children ?? []) {
      if (!before.has(child)) noteMaker(child, maker);
    }
  };
  for (const name of ["innerHTML", "outerHTML"] as const) {
    const markup = Object.getOwnPropertyDescriptor(proto, name)!;
    Object.defineProperty(proto, name, {
      ...markup,
      set(this: Element, text: string) {
        const parent = name === "innerHTML" ? this : this.parentElement;
        noted(parent, () => markup.set!.call(this, text));
      },
    });
  }
  const insert = proto.insertAdjacentHTML;
  proto.insertAdjacentHTML = function insertAdjacentHTML(where, text) {
    const isInside = /^(?:afterbegin|beforeend)$/i.test(where);
    noted(isInside ? this : this.parentElement, () => insert.call(this, where, text));
  };
}
