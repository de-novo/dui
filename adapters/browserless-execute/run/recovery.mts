// Whether an open page came back from an error by itself, as an open tab of a browser does.
import { window } from "../host/sandbox.mjs";
import { failures } from "../report/page-errors.mts";

/** The elements and the words. Identifiers and classes can differ when a part is made afresh. */
function drawing(): string {
  const { document } = window;
  const names = Array.from(document.querySelectorAll("*"), (element) => element.localName);
  return `${names.join(" ")}\n${document.body?.textContent ?? ""}`;
}

export class Recovery {
  /** What the page drew when nothing had failed. A page that failed while it opened has none. */
  #whole: string | null = null;

  note() {
    if (failures().length === 0) this.#whole = drawing();
  }

  /**
   * After new scripts for a page that had failed. A page can keep what it drew in place of the part
   * that failed, also after the repair: only one that opens with the new scripts shows what they
   * say. A page that worked before stays open while it fails, so that it can take in the repair.
   */
  needsFreshPage(): boolean {
    if (this.#whole === null) return true;
    return failures().length === 0 && drawing() !== this.#whole;
  }
}
