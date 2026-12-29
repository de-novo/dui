// Interfaces of the platform that the DOM engine lacks: AnimationEvent (CSS Animations 1 §4.1),
// TextEvent (UI Events §legacy) and History.scrollRestoration (HTML §7.2.5).
// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { installMediaRanges } from "./media-ranges.mts";
import { define, window } from "./sandbox.mjs";

type Page = Window & typeof globalThis;
type AnimationInit = EventInit & {
  animationName?: string;
  elapsedTime?: number;
  pseudoElement?: string;
};

function finite(page: Page, value: unknown) {
  const number = Number(value);
  if (!Number.isFinite(number))
    throw new page.TypeError("The elapsed time is not a finite number.");
  return number;
}

export function installAnimationEvent(page: Page = window) {
  if (typeof page.AnimationEvent === "function") return;
  class AnimationEvent extends page.Event {
    readonly #name: string;
    readonly #elapsed: number;
    readonly #pseudo: string;
    constructor(type: string, init: AnimationInit = {}) {
      super(type, init);
      this.#name = String(init?.animationName ?? "");
      this.#elapsed = finite(page, init?.elapsedTime ?? 0);
      this.#pseudo = String(init?.pseudoElement ?? "");
    }
    get animationName() {
      return this.#name;
    }
    get elapsedTime() {
      return this.#elapsed;
    }
    get pseudoElement() {
      return this.#pseudo;
    }
  }
  define("AnimationEvent", AnimationEvent, page);
}

/** A TextEvent has no constructor: a page gets one from `document.createEvent("TextEvent")`. */
export function installTextEvent(page: Page = window) {
  if (Reflect.has(page, "TextEvent")) return;
  const texts = new WeakMap<object, string>();
  class TextEvent extends page.UIEvent {
    constructor() {
      super("");
      throw new page.TypeError("Illegal constructor");
    }
    get data() {
      return texts.get(this) ?? "";
    }
    initTextEvent(
      type: string,
      bubbles = false,
      cancelable = false,
      view: Window | null = null,
      data = "undefined",
    ) {
      // An event on its way keeps what it says.
      if (this.eventPhase !== this.NONE) return;
      this.initUIEvent(type, bubbles, cancelable, view, 0);
      texts.set(this, String(data));
    }
  }
  define("TextEvent", TextEvent, page);
  const documents = page.Document.prototype;
  const createEvent = documents.createEvent;
  documents.createEvent = function (this: Document, type: string) {
    if (String(type).toLowerCase() !== "textevent") return createEvent.call(this, type);
    return Object.setPrototypeOf(createEvent.call(this, "UIEvent"), TextEvent.prototype);
  } as typeof createEvent;
}

/** Each entry of the session history has its own mode; a new entry takes that of the entry before it. */
export function installScrollRestoration(page: Page = window) {
  const histories = page.History.prototype;
  if ("scrollRestoration" in histories) return;
  const modes = new WeakMap<object, ScrollRestoration>();
  const session = (history: History) => {
    const inside = idlUtils.implForWrapper(history);
    inside._guardAgainstInactiveDocuments();
    return inside._window._sessionHistory;
  };
  const sessions = Object.getPrototypeOf(session(page.history));
  const add = sessions.addEntryAfterCurrentEntry;
  sessions.addEntryAfterCurrentEntry = function (entry: object) {
    modes.set(entry, modes.get(this.currentEntry) ?? "auto");
    return add.call(this, entry);
  };
  Object.defineProperty(histories, "scrollRestoration", {
    configurable: true,
    enumerable: true,
    get(this: History) {
      return modes.get(session(this).currentEntry) ?? "auto";
    },
    set(this: History, mode: unknown) {
      const { currentEntry } = session(this);
      const word = String(mode);
      if (word === "auto" || word === "manual") modes.set(currentEntry, word);
    },
  });
}

export function installStandardInterfaces() {
  installMediaRanges(window);
  installAnimationEvent();
  installTextEvent();
  installScrollRestoration();
}
