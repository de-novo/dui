// The place of the parser in the document. A parser-inserted classic script runs when its end tag
// is parsed, so it finds nothing of what stands behind it:
// https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-incdata
//
// The document is parsed whole before the first script. This takes the nodes behind a script out
// and appends the same nodes again, each to the element that the parser put it in. Handles, sheets
// and frames of the shipped document stay what they are.
import { quietly } from "../host/quiet-moves.mts";
import { withoutParserRecords } from "../host/script-observers.mts";
import { window } from "../host/sandbox.mjs";

// The page can replace these later.
const { appendChild, removeChild, contains } = window.Node.prototype;

type Held = { parent: Node; nodes: Node[] };

/** The nodes that the parser has not reached, the innermost element first. */
let held: Held[] = [];
let hasStarted = false;

function append({ parent }: Held, node: Node) {
  quietly(node, () => Reflect.apply(appendChild, parent, [node]));
}

/** Takes out what stands behind `node` in the tree that has it. */
function holdBehind(node: Node) {
  const inner: Held[] = [];
  for (let at = node; at.parentNode; at = at.parentNode) {
    const parent = at.parentNode;
    const nodes: Node[] = [];
    while (at.nextSibling) {
      const next = at.nextSibling;
      quietly(next, () => Reflect.apply(removeChild, parent, [next]));
      nodes.push(next);
    }
    if (nodes.length) inner.push({ parent, nodes });
  }
  held = [...inner, ...held];
}

/** Parses on to the end of `script`. The scripts come in the order of the document. */
export function parseTo(script: Element) {
  withoutParserRecords(() => {
    if (!hasStarted) {
      hasStarted = true;
      holdBehind(script);
      return;
    }
    while (held.length) {
      const place = held[0]!;
      const node = place.nodes.shift();
      if (!node) {
        held.shift();
        continue;
      }
      const isReached = Reflect.apply(contains, node, [script]);
      if (isReached) holdBehind(script);
      append(place, node);
      if (isReached) return;
    }
  });
}

/** Parses the rest of the document. */
export function parseRest() {
  withoutParserRecords(() => {
    for (const place of held) for (const node of place.nodes) append(place, node);
    held = [];
  });
}
