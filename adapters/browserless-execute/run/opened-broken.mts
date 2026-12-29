// When a page that opened with errors is opened afresh. It can keep what it drew in place of the part
// that failed, also after the repair. But many pages raise an error at every opening and are whole all
// the same, as after a request that nobody answers: loading such a page again would help nobody.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { loggedErrors, errors as raisedErrors } from "../host/error-handles.mts";
import type { ErrorEvidence } from "../host/error-handles.mts";
import { openedWithPath } from "../host/options.mjs";
import { window } from "../host/sandbox.mjs";
import { servedAt } from "../network/served-origin.mts";
import { artifactFrames } from "../provenance/frames.mts";
import { isOfReplaced } from "../report/page-errors.mts";

const SAYS_NOTHING = "script, style, template, noscript, link, meta";
const SHOWS_ITSELF =
  "img, svg, canvas, video, audio, iframe, object, embed, input, button, select, textarea, hr, progress, meter";

/** Whether nothing in the body can be seen, whatever its styles are. */
function isEmpty(): boolean {
  const { document, NodeFilter } = window;
  if (!document.body) return true;
  const { SHOW_ELEMENT, SHOW_TEXT, FILTER_ACCEPT, FILTER_SKIP, FILTER_REJECT } = NodeFilter;
  const seen = document.createTreeWalker(document.body, SHOW_ELEMENT | SHOW_TEXT, (node: Node) => {
    if (node.nodeType === node.TEXT_NODE) {
      return node.nodeValue?.trim() ? FILTER_ACCEPT : FILTER_SKIP;
    }
    const element = node as Element;
    if (element.matches(SAYS_NOTHING)) return FILTER_REJECT;
    return element.shadowRoot || element.matches(SHOWS_ITSELF) ? FILTER_ACCEPT : FILTER_SKIP;
  });
  return seen.nextNode() === null;
}

/** What an error is known by when the page is opened again: its line can move with every edit. */
function nameOf({ message, stack }: ErrorEvidence): string {
  const address = artifactFrames(stack).flatMap(({ file }) => servedAt(file)?.url ?? [])[0];
  return JSON.stringify([message, address === undefined ? null : new URL(address).pathname]);
}

/** The names of the errors that the page before this one was opened afresh for. */
function namesBefore(): Set<string> {
  if (!openedWithPath || !existsSync(openedWithPath)) return new Set();
  return new Set(readFileSync(openedWithPath, "utf8").split("\n"));
}

/**
 * Tells of the page as it is now whether the scripts that it loads later need a fresh one. An error
 * that the page before had too was not helped by opening it again. Then only a save that this page
 * shows nothing of can be a repair that it did not take in.
 */
export function repairOfOpening(): (isRedrawn: boolean) => boolean {
  // Also what the page caught and logged: it may have drawn something else then.
  const failed = [...raisedErrors, ...loggedErrors];
  const names = failed.map(nameOf);
  const before = namesBefore();
  const needsFresh = failed.length > 0 && isEmpty();
  return (isRedrawn) => {
    const isRepaired = failed.some(
      (error, at) => isOfReplaced(error) && !(isRedrawn && before.has(names[at])),
    );
    if (!needsFresh && !isRepaired) return false;
    if (openedWithPath) writeFileSync(openedWithPath, names.join("\n"));
    return true;
  };
}
