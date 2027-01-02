// What the worker reads behind the objects of the page, where the page cannot replace it. The
// names are those that the worker's own files use.
import type { Document } from "../objects.mts";
import { current, ownerOf } from "./current.mts";
import { hooks } from "./hooks.mts";
import { openScope } from "./scope.mts";

const NOTHING = 0xffffffff;
const read = (inner: Inner, owner: string, name: string, ...values: unknown[]): any =>
  inner.page.member(owner, name, inner.handle, ...values);

class Inner {
  /** Who keeps the inner object keeps the object of the page. */
  wrapper?: object;
  constructor(
    readonly handle: number,
    readonly page: Document,
  ) {}
  get _globalObject() {
    return this.page.global;
  }
  /** The listeners by the name of their event. */
  get _eventListeners() {
    const all: Record<string, true[]> = Object.create(null);
    for (const name of this.page.call("listened", [this.handle]) as string[]) {
      (all[name] ??= []).push(true);
    }
    return all;
  }
}
class InnerNode extends Inner {
  /** Also the closed one, which the page does not get. */
  get _shadowRoot(): object | null {
    return implForWrapper(this.page.call("shadow", [this.handle])) ?? null;
  }
  get _isShown(): boolean {
    return read(this, "Element", "matches", ":popover-open");
  }
  // The kind of a node and the name of an element never change.
  #type?: number;
  #name?: string;
  get nodeType(): number {
    return (this.#type ??= read(this, "Node", "nodeType") as number);
  }
  get nodeValue(): string | null {
    return read(this, "Node", "nodeValue");
  }
  get localName(): string {
    return (this.#name ??= read(this, "Element", "localName") as string);
  }
  get _mode() {
    return read(this, "Document", "compatMode") === "BackCompat" ? "quirks" : "no-quirks";
  }
  getAttributeNS(namespace: null, name: string): string | null {
    return read(this, "Element", "getAttributeNS", namespace, name);
  }
  setAttributeNS(namespace: null, name: string, value: string) {
    read(this, "Element", "setAttributeNS", namespace, name, value);
  }
  removeAttributeNS(namespace: null, name: string) {
    read(this, "Element", "removeAttributeNS", namespace, name);
  }
}
class InnerLink extends InnerNode {
  _activationBehavior(event: object) {
    this.page.call("act", [this.handle, this.page.handle(event) ?? NOTHING]);
  }
}
/** The worker writes these four fields of an error before the page sees it. */
class InnerEvent extends Inner {
  get error() {
    return read(this, "ErrorEvent", "error");
  }
}
for (const name of ["message", "filename", "lineno", "colno"]) {
  Object.defineProperty(InnerEvent.prototype, name, {
    get(this: Inner) {
      return read(this, "ErrorEvent", name);
    },
    set(this: Inner, value: unknown) {
      this.page.call("set_field", [this.handle], "ErrorEvent", name, value);
    },
  });
}
class InnerLocation extends Inner {
  /** The address of the page, or the one that the worker asks about. */
  declare readonly _url?: string;
  get href(): string {
    return this._url ?? read(this, "Location", "href");
  }
  _locationObjectNavigate(address: string, { replace }: { replace?: boolean } = {}) {
    this.page.call("navigate", [Number(replace ?? false)], address);
  }
  reload() {
    hooks.notImplemented("navigation to another Document");
  }
  get hash(): string {
    return read(this, "Location", "hash");
  }
  get pathname(): string {
    return read(this, "Location", "pathname");
  }
}
/** The entries of the history. The worker compares them by their identity. */
class Session {
  readonly #entries = new Map<number, object>();
  get currentEntry() {
    const number = current().call("entry", []) as number;
    let entry = this.#entries.get(number);
    if (!entry) this.#entries.set(number, (entry = {}));
    return entry;
  }
  traverseByDelta(delta: number) {
    current().call("go_by", [delta]);
  }
}
class InnerHistory extends Inner {
  readonly _window = { _sessionHistory: new Session() };
}
class InnerSignal extends Inner {
  get aborted(): boolean {
    return read(this, "AbortSignal", "aborted");
  }
  get reason(): unknown {
    return read(this, "AbortSignal", "reason");
  }
  _addAlgorithm(run: () => void) {
    this.page.call("on_abort", [this.handle], run);
  }
  _signalAbort(reason: unknown) {
    this.page.call("abort", [this.handle], reason);
  }
}

/** A `Blob` or a `File`. */
class InnerBlob extends Inner {
  get _bytes(): Uint8Array {
    return this.page.call("bytes", [this.handle]);
  }
  get type(): string {
    return read(this, "Blob", "type");
  }
  get name(): string {
    return read(this, "File", "name");
  }
  get lastModified(): number {
    return read(this, "File", "lastModified");
  }
}

class InnerException extends Inner {
  get name(): string {
    return read(this, "DOMException", "name");
  }
  get message(): string {
    return read(this, "DOMException", "message");
  }
}

class InnerFormData extends Inner {
  get _entries() {
    const all = this.page.entries(this.handle);
    return Array.from(all, ({ name, value }) => ({ name, value: tryImplForWrapper(value) }));
  }
}

/** The list of the keywords in one attribute. */
export class InnerTokens {
  _element?: { _localName: string; _namespaceURI: string };
  _attributeLocalName?: string;
  _validationSteps(_token: string): boolean {
    throw new (current().page.TypeError)("The list does not say which keywords it supports.");
  }
}

const inners = new WeakMap<object, object>();
function innerFor(wrapper: unknown, handle: number, page: Document): object {
  const kinds: [string, new (handle: number, page: Document) => object][] = [
    ["HTMLAnchorElement", InnerLink],
    ["HTMLAreaElement", InnerLink],
    ["Node", InnerNode],
    ["Event", InnerEvent],
    ["Location", InnerLocation],
    ["History", InnerHistory],
    ["AbortSignal", InnerSignal],
    ["Blob", InnerBlob],
    ["FormData", InnerFormData],
    ["DOMException", InnerException],
  ];
  if (page.isKind(wrapper, "DOMTokenList")) return new InnerTokens();
  return new (kinds.find(([name]) => page.isKind(wrapper, name))?.[1] ?? Inner)(handle, page);
}

export function implForWrapper(wrapper: unknown): any {
  const page = ownerOf(wrapper);
  if (!page) return undefined;
  const own = wrapper as object;
  let inner = inners.get(own);
  if (!inner) {
    inners.set(own, (inner = innerFor(wrapper, page.handle(wrapper)!, page)));
    if (inner instanceof Inner) inner.wrapper = own;
  }
  return inner;
}
export const wrapperForImpl = (inner: unknown): any =>
  inner instanceof Inner ? inner.page.object(inner.handle) : undefined;
export const tryWrapperForImpl = (inner: unknown): any => wrapperForImpl(inner) ?? inner;
export const tryImplForWrapper = (wrapper: unknown): any => implForWrapper(wrapper) ?? wrapper;
/** Where the URL library of the worker keeps its classes. */
export const ctorRegistrySymbol = Symbol.for("[webidl2js] constructor registry");
export default {
  implForWrapper,
  tryImplForWrapper,
  wrapperForImpl,
  tryWrapperForImpl,
  ctorRegistrySymbol,
  /** jsdom begins the interfaces of a new scope with it. */
  initCtorRegistry: openScope,
};
