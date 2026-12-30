// Opens the document of the worker on the DOM in Rust.
import { EventEmitter } from "node:events";
import vm from "node:vm";
import urls from "whatwg-url/webidl2js-wrapper.js";
import wasm from "dui-dom.wasm";
import { rules } from "../../browserless-execute/worker-rules.mts";
import { createDocument } from "../objects.mts";
import { current, open } from "./current.mts";
import environment from "./environment.mts";
import { hooks } from "./hooks.mts";
import { collect } from "./v8.mts";
import { hearUnhandled, reportException } from "./events.mts";
import { implementation } from "./implementation.mts";
import { implForWrapper, InnerTokens } from "./utils.mts";

type Load = (url: string, element: Element) => Promise<Response>;
type Options = {
  url: string;
  virtualConsole: VirtualConsole;
  resources: { interceptors: Load[] };
};
/** Each window gets an instance of its own, with its own memory. */
const compiled = new WebAssembly.Module(wasm);
// The module has a copy. Who takes the bytes over does not keep them, which ends four megabytes.
structuredClone(wasm.buffer, { transfer: [wasm.buffer] });
const DOCUMENT = 1;
const NOTHING = 0xffffffff;

export class VirtualConsole extends EventEmitter {}
/** How the worker answers what an element of the page loads. */
export const requestInterceptor =
  (answer: (request: { url: string }, context: { element: Element }) => Promise<Response>): Load =>
  (url, element) =>
    answer({ url }, { element });

/** The result of a page that used an API that is not built would be wrong. Nothing can catch it. */
function end(error: Error) {
  process.stderr.write(`${error.stack ?? error.message}\n`);
  process.exit(1);
}

export class JSDOM {
  readonly window: any;
  readonly virtualConsole: VirtualConsole;
  readonly #realm: vm.Context;
  readonly #source: Buffer;

  constructor(html: string, { url, virtualConsole, resources }: Options) {
    this.virtualConsole = virtualConsole;
    this.#source = Buffer.from(html);
    this.#realm = vm.createContext(vm.constants.DONT_CONTEXTIFY);
    const page = createDocument(compiled, this.#realm, {
      report: (error) => reportException(this.window, error),
      refused: end,
      collect,
      later: (run) => hooks.later(run),
      activate(element, event) {
        const inner = implForWrapper(element);
        if (inner._activationBehavior) inner._activationBehavior(event);
        else page.call("act", [inner.handle, page.handle(event) ?? NOTHING]);
      },
      supports(element, attribute, keyword) {
        const tokens = new InnerTokens();
        const owner = page.handle(element)!;
        tokens._element = {
          _localName: page.member("Element", "localName", owner) as string,
          _namespaceURI: page.member("Element", "namespaceURI", owner) as string,
        };
        tokens._attributeLocalName = attribute;
        return tokens._validationSteps(keyword);
      },
      leave(to, replace) {
        implForWrapper(page.global.location)._locationObjectNavigate(to, { replace });
      },
      reload: () => implForWrapper(page.global.location).reload(),
      traverse(delta) {
        implForWrapper(page.global.history)._window._sessionHistory.traverseByDelta(delta);
      },
      scroll: (axis) => rules.dui_scroll_view(axis),
      usedSize: (...args) => hooks.usedSize(...args),
      loseFocus: () => hooks.focusLost(),
      notImplemented: (what) => hooks.notImplemented(what),
    });
    open(page);
    hooks.notImplemented = (what) => {
      const error = new Error(`Not implemented: ${what}`);
      virtualConsole.emit("jsdomError", Object.assign(error, { type: "not-implemented" }));
    };
    this.window = page.global;
    for (const Class of [urls.URL, urls.URLSearchParams]) Class.install(page.global, ["Window"]);
    const { innerWidth, innerHeight } = environment;
    hearUnhandled((error) => void virtualConsole.emit("jsdomError", error));
    page.call("open", [innerWidth, innerHeight], html, url);
    const { Location, Navigator } = this.window;
    // The worker notes who reads the address.
    for (const part of ["hash", "pathname"]) {
      answer(Location.prototype, part, (address) => implForWrapper(address)[part]);
    }
    const languages = page.page.Array.of("en-US", "en");
    answer(Navigator.prototype, "languages", () => Object.freeze(languages));
    // The worker says how many processors a page finds.
    answer(
      Navigator.prototype,
      "hardwareConcurrency",
      () => implementation.prototype.hardwareConcurrency,
    );
    loadStyleSheets(resources.interceptors[0], virtualConsole);
  }
  getInternalVMContext() {
    return this.#realm;
  }
  /** The worker opened this dialog with `showModal`, or closed it. */
  markModal(dialog: Element, modal: boolean) {
    const page = current();
    page.call("mark_modal", [page.handle(dialog)!, Number(modal)]);
  }
  /** Where the parser found an element. None for one that the page made. */
  nodeLocation(node: Element) {
    const page = current();
    const place = page.call("place", [page.handle(node)!]) as string[] | null;
    if (!place) return null;
    const [startOffset, open, close] = place.map(
      (end) => this.#source.toString("utf8", 0, Number(end)).length,
    );
    return { startOffset, startTag: { endOffset: open }, endTag: { startOffset: close } };
  }
  /** Markup in a document of its own, where nothing runs or loads. */
  static fragment(markup: string) {
    const page = current();
    const { member } = page;
    const maker = page.handle(member("Document", "implementation", DOCUMENT))!;
    const other = page.handle(member("DOMImplementation", "createHTMLDocument", maker, ""))!;
    const template = page.handle(member("Document", "createElement", other, "template"))!;
    member("Element", "innerHTML=", template, markup);
    return member("HTMLTemplateElement", "content", template) as DocumentFragment;
  }
}

/** Lets the worker answer an attribute of an interface. */
function answer(prototype: object, name: string, read: (self: unknown) => unknown) {
  const own = Object.getOwnPropertyDescriptor(prototype, name)!;
  const { get } = Object.getOwnPropertyDescriptor(
    {
      get [name]() {
        return read(this);
      },
    },
    name,
  )!;
  Object.setPrototypeOf(get, current().page.Function);
  Object.defineProperty(prototype, name, { ...own, get });
}

const SHEETS = `link[rel~="stylesheet" i][href]:is(:not([type]), [type=""], [type="text/css"])`;
/** Tells each style sheet link of the document whether its sheet came. */
function loadStyleSheets(load: Load, messages: VirtualConsole) {
  const page = current();
  const asked = new WeakMap<Element, string>();
  const read = (name: string, link: number) => page.member("HTMLLinkElement", name, link) as string;
  const look = () => {
    const links = page.member("Document", "querySelectorAll", DOCUMENT, SHEETS) as Element[];
    for (let i = 0; i < links.length; i++) {
      const link = page.handle(links[i])!;
      const href = read("href", link);
      if (!href || asked.get(links[i]) === href) continue;
      asked.set(links[i], href);
      const tell = (event: string, text?: string) => {
        page.call("sheet_came", [link], text);
        page.call("tell", [page.handle(links[i])!], event);
      };
      load(href, links[i])
        .then(async (answer) => {
          if (!answer.ok) return;
          const text = await answer.text();
          const imports = page.call("sheet_imports", [], text) as string[];
          let event = "load";
          for (let j = 0; j < imports.length; j++) {
            const url = imports[j];
            const ok = await load(url, links[i]).then(
              (response) => response.ok,
              () => false,
            );
            if (ok) continue;
            event = "error";
            page.call("failed_import", [], url);
            const error = new Error('Could not load link: "' + url + '"');
            messages.emit("jsdomError", Object.assign(error, { type: "resource-loading" }));
          }
          return { text, event };
        })
        .then(
          (sheet) => (sheet ? tell(sheet.event, sheet.text) : tell("error")),
          () => tell("error"),
        );
    }
  };
  look();
  const watch = page.member("MutationObserver", "", NOTHING, () => {
    // What nobody takes stays, and keeps its nodes.
    page.heard(handle);
    look();
  });
  const handle = page.handle(watch)!;
  page.call("own_observer", [handle]);
  const options = { childList: true, subtree: true, attributeFilter: ["href", "rel", "type"] };
  const document = page.object(DOCUMENT);
  page.member("MutationObserver", "observe", handle, document, options);
}
