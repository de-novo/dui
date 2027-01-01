// What the worker reads behind the objects of the page, where the page cannot replace it. The
// names are those that the worker's own files use.
import { current } from "./current.mts";
import { hooks } from "./hooks.mts";

const NOTHING = 0xffffffff;
const read = (owner: string, name: string, handle: number, ...values: unknown[]): any =>
  current().member(owner, name, handle, ...values);

class Inner {
  /** Who keeps the inner object keeps the object of the page. */
  wrapper?: object;
  constructor(readonly handle: number) {}
  get _globalObject() {
    return current().global;
  }
  /** The listeners by the name of their event. */
  get _eventListeners() {
    const all: Record<string, true[]> = Object.create(null);
    for (const name of current().call("listened", [this.handle]) as string[]) {
      (all[name] ??= []).push(true);
    }
    return all;
  }
}
class InnerNode extends Inner {
  /** Also the closed one, which the page does not get. */
  get _shadowRoot(): object | null {
    return implForWrapper(current().call("shadow", [this.handle])) ?? null;
  }
  get _isShown(): boolean {
    return read("Element", "matches", this.handle, ":popover-open");
  }
  // The kind of a node and the name of an element never change.
  #type?: number;
  #name?: string;
  get nodeType(): number {
    return (this.#type ??= read("Node", "nodeType", this.handle) as number);
  }
  get nodeValue(): string | null {
    return read("Node", "nodeValue", this.handle);
  }
  get localName(): string {
    return (this.#name ??= read("Element", "localName", this.handle) as string);
  }
  get _mode() {
    return read("Document", "compatMode", this.handle) === "BackCompat" ? "quirks" : "no-quirks";
  }
  getAttributeNS(namespace: null, name: string): string | null {
    return read("Element", "getAttributeNS", this.handle, namespace, name);
  }
  setAttributeNS(namespace: null, name: string, value: string) {
    read("Element", "setAttributeNS", this.handle, namespace, name, value);
  }
  removeAttributeNS(namespace: null, name: string) {
    read("Element", "removeAttributeNS", this.handle, namespace, name);
  }
}
class InnerLink extends InnerNode {
  _activationBehavior(event: object) {
    current().call("act", [this.handle, current().handle(event) ?? NOTHING]);
  }
}
/** The worker writes these four fields of an error before the page sees it. */
class InnerEvent extends Inner {
  get error() {
    return read("ErrorEvent", "error", this.handle);
  }
}
for (const name of ["message", "filename", "lineno", "colno"]) {
  Object.defineProperty(InnerEvent.prototype, name, {
    get(this: Inner) {
      return read("ErrorEvent", name, this.handle);
    },
    set(this: Inner, value: unknown) {
      current().call("set_field", [this.handle], "ErrorEvent", name, value);
    },
  });
}
class InnerLocation extends Inner {
  /** The address of the page, or the one that the worker asks about. */
  declare readonly _url?: string;
  get href(): string {
    return this._url ?? read("Location", "href", this.handle);
  }
  _locationObjectNavigate(address: string, { replace }: { replace?: boolean } = {}) {
    current().call("navigate", [Number(replace ?? false)], address);
  }
  reload() {
    hooks.notImplemented("navigation to another Document");
  }
  get hash(): string {
    return read("Location", "hash", this.handle);
  }
  get pathname(): string {
    return read("Location", "pathname", this.handle);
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
    return read("AbortSignal", "aborted", this.handle);
  }
  get reason(): unknown {
    return read("AbortSignal", "reason", this.handle);
  }
  _addAlgorithm(run: () => void) {
    current().call("on_abort", [this.handle], run);
  }
  _signalAbort(reason: unknown) {
    current().call("abort", [this.handle], reason);
  }
}

/** A `Blob` or a `File`. */
class InnerBlob extends Inner {
  get _bytes(): Uint8Array {
    return current().call("bytes", [this.handle]);
  }
  get type(): string {
    return read("Blob", "type", this.handle);
  }
  get name(): string {
    return read("File", "name", this.handle);
  }
  get lastModified(): number {
    return read("File", "lastModified", this.handle);
  }
}

class InnerFormData extends Inner {
  get _entries() {
    const all = current().entries(this.handle);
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
function innerFor(wrapper: unknown, handle: number): object {
  const page = current();
  const kinds: [string, new (handle: number) => object][] = [
    ["HTMLAnchorElement", InnerLink],
    ["HTMLAreaElement", InnerLink],
    ["Node", InnerNode],
    ["Event", InnerEvent],
    ["Location", InnerLocation],
    ["History", InnerHistory],
    ["AbortSignal", InnerSignal],
    ["Blob", InnerBlob],
    ["FormData", InnerFormData],
  ];
  if (page.isKind(wrapper, "DOMTokenList")) return new InnerTokens();
  return new (kinds.find(([name]) => page.isKind(wrapper, name))?.[1] ?? Inner)(handle);
}

export function implForWrapper(wrapper: unknown): any {
  const handle = current().handle(wrapper);
  if (handle === undefined) return undefined;
  const own = wrapper as object;
  let inner = inners.get(own);
  if (!inner) {
    inners.set(own, (inner = innerFor(wrapper, handle)));
    if (inner instanceof Inner) inner.wrapper = own;
  }
  return inner;
}
export const wrapperForImpl = (inner: unknown): any =>
  inner instanceof Inner ? current().object(inner.handle) : undefined;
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
};
