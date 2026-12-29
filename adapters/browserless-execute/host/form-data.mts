// Only the host can retain realm-local DOM wrappers, call page getters and
// dispatch events. Rust orders those operations and validates the observations.
import data from "jsdom/lib/generated/idl/FormData.js";
import event from "jsdom/lib/generated/idl/Event.js";
import formElement from "jsdom/lib/generated/idl/HTMLFormElement.js";
import html from "jsdom/lib/generated/idl/HTMLElement.js";
import select from "jsdom/lib/generated/idl/HTMLSelectElement.js";
import svg from "jsdom/lib/generated/idl/SVGElement.js";
import documentIdl from "jsdom/lib/generated/idl/Document.js";
import handlers from "jsdom/lib/jsdom/living/helpers/create-event-accessor.js";
import htmlNode from "jsdom/lib/jsdom/living/nodes/HTMLElement-impl.js";
import svgNode from "jsdom/lib/jsdom/living/nodes/SVGElement-impl.js";
// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idl from "jsdom/lib/generated/idl/utils.js";
import { formData as code, putText, rules } from "../worker-rules.mts";

type Page = Window & typeof globalThis;
type Form = { _globalObject: Page; _dispatch(event: object): void };
type Field = Pick<Element, "getAttributeNS" | "parentNode"> & { _localName: string; form?: Form };

// Shared across installed Windows. A different Window's constructor still
// sees the same form, and its getter accepts a genuine foreign event.
const constructing = new WeakSet<Form>();
const prototypes = new WeakMap<Page, object>();
const payloads = new WeakMap<object, FormData>();
const windowHandlers = new WeakMap<Page, PropertyDescriptor>();

function isObject(value: unknown): value is object {
  return (typeof value === "object" && value !== null) || typeof value === "function";
}

function makeEvent(
  page: Page,
  wrapper: object,
  type: string,
  init: EventInit,
  payload: FormData,
  isTrusted: boolean,
) {
  const result = event.setup(wrapper, page, [type, init], { isTrusted });
  payloads.set(result, payload);
  return result;
}

type HandlerHost = {
  _eventHandlers: { formdata?: unknown } | null;
  _ownerDocument?: { _defaultView: Page | null };
};
const pendingBodies = new WeakSet<object>();

// A template can supply the body long before its form is adopted.
// Resolve the context when the application reads or calls the handler.
function available(host: HandlerHost) {
  const value = host._eventHandlers?.formdata;
  const pending = isObject(value) && pendingBodies.has(value);
  const flags =
    (pending ? code.PENDING : 0) | (host._ownerDocument?._defaultView ? code.CONTEXT : 0);
  return rules.dui_form_data(code.READ_HANDLER, flags, 0) === code.ACCESS;
}

type HandlerTarget = {
  addEventListener(type: string, callback: object): void;
  removeEventListener(type: string, callback: object): void;
};
type HandlerElement = HandlerHost &
  HandlerTarget &
  Pick<Element, "getAttributeNS"> & {
    _globalEventChanged(name: string): void;
    _setEventHandlerFor(name: string, handler: object): void;
  };

// Reuse the engine's callback conversion and lazy content handler. Its
// generic listener sets the canceled flag directly, even for a noncancelable
// event. Forward the return through the event's own cancellation algorithm.
function invoke(this: object, event: { returnValue: boolean }) {
  const host = windowHandlers.has(this as Page) ? this : idl.implForWrapper(this);
  if (!available(host)) return;
  const handler = handlers.getCurrentEventHandlerValue(host, "formdata");
  event.returnValue = handler?.call(this, event) !== false;
}

function writeHandler(
  host: HandlerHost,
  target: HandlerTarget,
  value: unknown,
  assign: () => void,
) {
  const registered = host._eventHandlers && "formdata" in host._eventHandlers;
  const facts = (registered ? code.REGISTERED : 0) | (isObject(value) ? code.OBJECT : 0);
  switch (rules.dui_form_data(code.HANDLER, facts, 0)) {
    case code.IGNORE:
      return;
    case code.REMOVE:
      target.removeEventListener("formdata", invoke);
      delete host._eventHandlers!.formdata;
      return;
    case code.REPLACE:
      return assign();
    case code.REGISTER:
      // Reserve the engine's slot before assignment to avoid a second listener.
      (host._eventHandlers ??= Object.create(null)).formdata = null;
      assign();
      target.addEventListener("formdata", invoke);
      return;
    default:
      throw new Error("Invalid formdata handler operation.");
  }
}

// In outside-only documents the DOM does not bind content attributes.
// Use its lazy handler compiler at the actual attribute change, including
// detached innerHTML and frames, before a following script can add listeners.
export function bindFormDataAttributes() {
  for (const node of [htmlNode, svgNode]) {
    const proto = node.implementation.prototype as HandlerElement;
    const changed = proto._globalEventChanged;
    proto._globalEventChanged = function (name) {
      if (name !== "formdata") return changed.call(this, name);
      const source = this.getAttributeNS(null, "onformdata");
      const handler = source === null ? null : { body: source };
      if (handler) pendingBodies.add(handler);
      writeHandler(this, this, handler, () => this._setEventHandlerFor(name, handler!));
    };
  }
}

function installHandlers(page: Page) {
  const Type = page.TypeError;
  const { apply } = page.Reflect;
  function install(holder: object, accepts: (value: unknown) => boolean) {
    const native = Object.getOwnPropertyDescriptor(holder, "onformdata")!;
    if (holder === page) windowHandlers.set(page, native);
    function receiver(value: unknown) {
      if (holder === page && (value === null || value === undefined)) return page;
      if (!accepts(value)) throw new Type("Illegal invocation");
      return value as object;
    }
    const { onformdata } = Object.getOwnPropertyDescriptors({
      get onformdata() {
        const target = receiver(this);
        if (!windowHandlers.has(target as Page) && !available(idl.implForWrapper(target)))
          return null;
        return apply((windowHandlers.get(target as Page) ?? native).get!, target, []);
      },
      set onformdata(value: unknown) {
        const target = receiver(this);
        const impl = idl.implForWrapper(target);
        const view = windowHandlers.get(target as Page);
        writeHandler(view ? target : impl, impl, value, () =>
          apply((view ?? native).set!, target, [value]),
        );
      },
    });
    Object.setPrototypeOf(onformdata.get!, page.Function.prototype);
    Object.setPrototypeOf(onformdata.set!, page.Function.prototype);
    Object.defineProperty(holder, "onformdata", onformdata);
  }
  install(page.HTMLElement.prototype, html.is);
  install(page.SVGElement.prototype, svg.is);
  install(page.Document.prototype, documentIdl.is);
  install(page, (value) => prototypes.has(value as Page));
}

export function installFormData(page: Page) {
  const Type = page.TypeError;
  const Exception = page.DOMException;
  const { apply, construct, get } = page.Reflect;
  const ObjectType = page.Object;
  const concat = page.String.prototype.concat;
  function step(operation: number, fact = 0, length = 0) {
    const action = rules.dui_form_data(operation, fact, length);
    switch (action) {
      case code.TYPE_ERROR:
        throw new Type("Invalid form data arguments.");
      case code.NOT_FOUND:
        throw new Exception("The submitter does not belong to this form.", "NotFoundError");
      case code.INVALID_STATE:
        throw new Exception(
          "The form is already constructing its entry list.",
          "InvalidStateError",
        );
      default:
        return action;
    }
  }
  class FormDataEvent {
    get formData() {
      const payload = payloads.get(this);
      if (!payload) throw new Type("Illegal invocation");
      return payload;
    }
  }
  const prototype = FormDataEvent.prototype;
  Object.setPrototypeOf(FormDataEvent, page.Event);
  Object.setPrototypeOf(prototype, page.Event.prototype);
  Object.defineProperty(FormDataEvent, "length", { value: 2 });
  Object.defineProperty(prototype, Symbol.toStringTag, {
    value: "FormDataEvent",
    configurable: true,
  });
  Object.defineProperty(prototype, "formData", { enumerable: true });
  Object.setPrototypeOf(
    Object.getOwnPropertyDescriptor(prototype, "formData")!.get!,
    page.Function.prototype,
  );
  const EventConstructor = new Proxy(FormDataEvent, {
    apply() {
      throw new Type("FormDataEvent requires new.");
    },
    construct(_target, args, newTarget) {
      let action = step(code.EVENT, args.length);
      const init: EventInit = {};
      let type = "";
      let payload: unknown;
      for (;;) {
        switch (action) {
          case code.STRING:
            type = apply(concat, "", [args[0]]);
            action = step(action, isObject(args[1]) ? code.OBJECT : 0);
            continue;
          case code.BUBBLES:
            init.bubbles = Boolean(get(args[1], "bubbles"));
            break;
          case code.CANCELABLE:
            init.cancelable = Boolean(get(args[1], "cancelable"));
            break;
          case code.COMPOSED:
            init.composed = Boolean(get(args[1], "composed"));
            break;
          case code.FORM_DATA:
            payload = get(args[1], "formData");
            action = step(action, data.is(payload) ? code.OBJECT : 0);
            continue;
          case code.INITIALIZE:
            return makeEvent(
              page,
              construct(ObjectType, [], newTarget),
              type,
              init,
              payload as FormData,
              false,
            );
          default:
            throw new Error("Invalid FormDataEvent operation.");
        }
        action = step(action);
      }
    },
  });
  Object.defineProperty(prototype, "constructor", { value: EventConstructor });
  Object.defineProperty(page, "FormDataEvent", {
    value: EventConstructor,
    writable: true,
    configurable: true,
  });
  prototypes.set(page, prototype);
  installHandlers(page);

  const Original = page.FormData;
  const FormDataConstructor = new Proxy(Original, {
    apply() {
      throw new Type("FormData requires new.");
    },
    construct(_target, args, newTarget) {
      const form = args.length ? args[0] : undefined;
      const submitter = args.length > 1 ? args[1] : null;
      let facts = form === undefined ? code.OMITTED : formElement.is(form) ? 0 : code.NOT_FORM;
      if (submitter != null && !html.is(submitter)) facts |= code.NOT_HTML;
      const mode = step(code.ARGUMENTS, facts);
      // Let the engine read newTarget.prototype once, including for a
      // subclass in another Window. Do not invoke an application constructor.
      const result = data.setup(construct(ObjectType, [], newTarget), page);
      if (mode === code.EMPTY) return result;

      // Read native form ownership and attributes after prototype lookup,
      // which can reenter the constructor or move a submitter to another form.
      const owner: Form = idl.implForWrapper(form);
      const field: Field | null = idl.implForWrapper(submitter);
      facts = constructing.has(owner) ? code.CONSTRUCTING : 0;
      if (field) {
        facts |= code.SUBMITTER;
        if (field._localName === "input") facts |= code.INPUT;
        if (field._localName === "button") facts |= code.BUTTON;
        if (field.form === owner) facts |= code.OWNED;
        if (select.isImpl(field.parentNode)) facts |= code.IN_SELECT;
        if (
          field.getAttributeNS(null, "command") !== null ||
          field.getAttributeNS(null, "commandfor") !== null
        )
          facts |= code.COMMAND;
      }
      let action = step(mode, facts, putText(field?.getAttributeNS(null, "type") ?? ""));
      const realm = owner._globalObject;
      let live!: FormData;
      constructing.add(owner);
      try {
        while (action !== code.COPY) {
          switch (action) {
            case code.COLLECT:
              live = data.create(realm, [owner, field]);
              break;
            case code.FIRE: {
              const e = makeEvent(
                realm,
                Object.create(prototypes.get(realm)!),
                "formdata",
                { bubbles: true },
                live,
                true,
              );
              owner._dispatch(idl.implForWrapper(e));
              break;
            }
            default:
              throw new Error("Invalid FormData operation.");
          }
          action = step(action);
        }
      } finally {
        constructing.delete(owner);
      }
      // Read the current list after set/delete, which can replace the array.
      // Entries retain their File handles. Neither list aliases the other.
      idl.implForWrapper(result)._entries = idl.implForWrapper(live)._entries.slice();
      return result;
    },
  });
  // This interface and its operations are installed afresh for each Window.
  Object.setPrototypeOf(Original.prototype, page.Object.prototype);
  for (const key of Reflect.ownKeys(Original.prototype)) {
    const member = Object.getOwnPropertyDescriptor(Original.prototype, key)!.value;
    if (typeof member === "function") Object.setPrototypeOf(member, page.Function.prototype);
  }
  Object.defineProperty(Original.prototype, "constructor", { value: FormDataConstructor });
  Object.defineProperty(page, "FormData", { value: FormDataConstructor });
}
