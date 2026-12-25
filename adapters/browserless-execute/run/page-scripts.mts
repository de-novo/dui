// Which scripts of a served page made what is in it.
import path from "node:path";
import { fileURLToPath } from "node:url";
import { root, servedMode } from "../host/options.mjs";
import { window } from "../host/sandbox.mjs";
import { onElementCreated } from "../provenance/elements.mjs";
import type { Frame } from "../provenance/frames.mts";

// The scripts of the page on a stack, innermost first. A bundle can run its modules from text and
// name each one itself (`sourceURL`); such names tell the client from the application in one file.
export type Scripts = { modules: string[]; files: string[]; frames: Frame[] };
const served = path.join(root, "served") + path.sep;
export function scriptsOn(stack: string): Scripts {
  const places = [...stack.matchAll(/(?:\(|at )([^\s()]+):(\d+):(\d+)\)?$/gm)];
  // A module goes by its address, another script by its path.
  const frames = places
    .filter(([, name]) => name.includes(served))
    .map(([, name, line, column]) => ({
      file: name.startsWith("file:") ? fileURLToPath(name) : name,
      line: Number(line),
      column: Number(column),
    }));
  return {
    modules: places
      .map(([, name]) => name)
      .filter((name) => /^(?!(?:file|node|evalmachine):)[a-z][a-z.+-]*:/i.test(name)),
    files: frames.map(({ file }) => file),
    frames,
  };
}

const makers = new WeakMap<Element, Set<string>>();

/** The files of the scripts that created the element or wrote it as text. */
export function drawnBy(element: Element): string[] {
  return [...(makers.get(element) ?? [])];
}

/** Notes the innermost of `scripts` as one that made `element`. */
export function noteMaker(element: Element, { files }: Scripts) {
  if (!files.length) return;
  const known = makers.get(element);
  if (known) known.add(files[0]);
  else makers.set(element, new Set([files[0]]));
}

/** Notes from now on who draws. Markup that a script writes becomes elements without a creating call. */
export function noteDrawing() {
  if (!servedMode) return;
  onElementCreated((element: Element, stack: string) => noteMaker(element, scriptsOn(stack)));
  const proto = window.Element.prototype;
  // Runs `write`, which puts elements into `parent`, for the script that called it.
  const noted = (parent: Element | null, write: () => void) => {
    const scripts = scriptsOn(`${new Error().stack}`);
    const before = new Set(parent?.children);
    write();
    for (const child of parent?.children ?? []) {
      if (!before.has(child)) noteMaker(child, scripts);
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
