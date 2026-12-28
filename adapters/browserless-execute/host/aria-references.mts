// The worker rule owns conversion, search, scope, mutation and cache decisions.
// Only the binding can keep weak DOM handles, call iterators and enter jsdom's
// reaction stack. Never call an application's replacement DOM methods here.
// @ts-expect-error jsdom has no declarations for its private IDL brands.
import element from "jsdom/lib/generated/idl/Element.js";
// @ts-expect-error jsdom has no declarations for its private IDL brands.
import internals from "jsdom/lib/generated/idl/ElementInternals.js";
// @ts-expect-error jsdom has no declarations for its private IDL brands.
import shadowRoot from "jsdom/lib/generated/idl/ShadowRoot.js";
// @ts-expect-error jsdom has no declarations for its wrapper registry.
import idl from "jsdom/lib/generated/idl/utils.js";
import reactions from "jsdom/lib/jsdom/living/helpers/custom-elements.js";
// @ts-expect-error jsdom has no declarations for the attribute change hook.
import elementImpl from "jsdom/lib/jsdom/living/nodes/Element-impl.js";
import { ariaReferences, rules } from "../worker-rules.mts";

const { code, members } = ariaReferences;
const { dui_aria: step } = rules;
type Page = Window & typeof globalThis;
type Member = (typeof members)[number];
type TreeNode = {
  parentNode: TreeNode | null;
  host?: TreeNode;
  getRootNode(): TreeNode;
  _inclusiveDescendants(): Iterable<TreeNode>;
  getAttributeNS?(namespace: null, name: string): string | null;
};
type Target = {
  _reflectGetTheElement(): TreeNode;
  _reflectGetTheContentAttribute(name: string): string | null;
  _reflectSetTheContentAttribute(name: string, value: string): void;
  _reflectDeleteTheContentAttribute(name: string): void;
};
type Slot = {
  explicit?: WeakRef<TreeNode>[];
  cached?: readonly Element[];
};

// Key by the reflecting implementation, not by its element or its Window.
// Both adoption and calls through another Window's accessor preserve the slot.
const slots = new WeakMap<Target, Map<string, Slot>>();
function slotFor(target: Target, name: string) {
  let byName = slots.get(target);
  if (!byName) slots.set(target, (byName = new Map()));
  let slot = byName.get(name);
  if (!slot) byName.set(name, (slot = {}));
  return slot;
}

let observing = false;
function observeChanges() {
  if (observing) return;
  const prototype = elementImpl.implementation.prototype;
  const change = prototype._attributeChangeSteps;
  // All attribute paths (including Attr and NamedNodeMap) call this after
  // queuing the record and reaction, before a callback can read the slot.
  prototype._attributeChangeSteps = function (
    this: Target,
    name: string,
    old: string | null,
    value: string | null,
    namespace: string | null,
  ) {
    const slot = slots.get(this)?.get(name);
    if (
      slot &&
      step(code.CHANGE, Number(namespace === null), Number(slot.explicit !== undefined)) ===
        code.CLEAR
    ) {
      slot.explicit = undefined;
    }
    return change.call(this, name, old, value, namespace);
  };
  observing = true;
}

function tag(value: unknown) {
  if (value === null) return code.NULL;
  if (value === undefined) return code.UNDEFINED;
  if (typeof value === "function") return code.CALLABLE;
  if (typeof value !== "object") return code.OTHER;
  return element.is(value) ? code.ELEMENT : code.OBJECT;
}

function ancestors(node: TreeNode) {
  const handles = new Set<TreeNode>();
  for (;;) {
    switch (
      step(code.ANCESTOR, Number(node.parentNode !== null), Number(shadowRoot.isImpl(node)))
    ) {
      case code.PARENT:
        node = node.parentNode!;
        break;
      case code.HOST:
        node = node.host!;
        break;
      case code.STOP:
        return handles;
      default:
        throw new Error("Invalid ARIA tree instruction.");
    }
    handles.add(node);
  }
}

function explicit(node: TreeNode, references: WeakRef<TreeNode>[]) {
  const scope = ancestors(node);
  const result: Element[] = [];
  for (const reference of references) {
    const target = reference.deref();
    if (!target) continue;
    const root = target.getRootNode();
    if (step(code.VISIBLE, Number(target === root), Number(scope.has(root))) === code.TAKE) {
      result.push(idl.wrapperForImpl(target));
    }
  }
  return result;
}

function attributes(node: TreeNode, source: number, text: string) {
  const ids = new Map<string, TreeNode>();
  for (const candidate of node.getRootNode()._inclusiveDescendants()) {
    const id = candidate.getAttributeNS?.(null, "id") ?? "";
    if (step(code.INDEX, id.length, Number(ids.has(id))) === code.TAKE) ids.set(id, candidate);
  }
  const result: Element[] = [];
  function lookup(id: string) {
    const candidate = ids.get(id);
    if (step(code.MATCH, Number(candidate !== undefined), 0) === code.TAKE) {
      result.push(idl.wrapperForImpl(candidate));
    }
  }
  if (source === code.LITERAL) {
    lookup(text);
  } else {
    let start = -1;
    for (let i = 0; i <= text.length; i++) {
      const unit = i === text.length ? code.EOF : text.charCodeAt(i);
      switch (step(code.TOKEN, unit, Number(start !== -1))) {
        case code.START:
          start = i;
          break;
        case code.END:
          lookup(text.slice(start, i));
          start = -1;
          break;
      }
    }
  }
  return result;
}

function write(target: Target, name: string, slot: Slot, action: number, values: TreeNode[]) {
  for (;;) {
    switch (action) {
      case code.CLEAR:
        slot.explicit = undefined;
        break;
      case code.REMOVE:
        return target._reflectDeleteTheContentAttribute(name);
      case code.SET_EMPTY:
        target._reflectSetTheContentAttribute(name, "");
        break;
      case code.INSTALL:
        slot.explicit = values.map((value) => new WeakRef(value));
        return;
      default:
        throw new Error("Invalid ARIA mutation instruction.");
    }
    action = step(action, 0, 0);
  }
}

export function installAriaReferences(page: Page) {
  observeChanges();
  const Type = page.TypeError;
  const ArrayType = page.Array;
  const { get, apply } = page.Reflect;

  function convert(action: number, input: unknown, values: TreeNode[]) {
    let current = input;
    let method: () => unknown;
    let iterator: object;
    let next: () => unknown;
    let result: object;
    for (;;) {
      let fact: number;
      switch (action) {
        case code.INPUT_ONE:
        case code.INPUT_LIST:
          fact = tag(input);
          break;
        case code.ITERATOR_METHOD:
          fact = tag((method = get(input as object, Symbol.iterator)));
          break;
        case code.OPEN:
          fact = tag((iterator = apply(method!, input, []) as object));
          break;
        case code.NEXT_METHOD:
          fact = tag((next = get(iterator!, "next")));
          break;
        case code.NEXT:
          fact = tag((result = apply(next!, iterator!, []) as object));
          break;
        case code.DONE:
          fact = Number(Boolean(get(result!, "done")));
          break;
        case code.ITEM:
          fact = tag((current = get(result!, "value")));
          break;
        case code.STAGE:
        case code.STAGE_ONE:
          values.push(idl.implForWrapper(current));
          fact = 0;
          break;
        case code.CLEAR:
        case code.SET_EMPTY:
          return action;
        case code.TYPE_ERROR:
          throw new Type("Invalid ARIA element reference.");
        default:
          throw new Error("Invalid ARIA conversion instruction.");
      }
      action = step(action, fact, 0);
    }
  }

  function read(target: Target, member: Member, slot: Slot, action: number) {
    const node = target._reflectGetTheElement();
    const text = target._reflectGetTheContentAttribute(member.attribute);
    const source = step(action, Number(slot.explicit !== undefined), Number(text !== null));
    let values: Element[] = [];
    switch (source) {
      case code.EXPLICIT:
        values = explicit(node, slot.explicit!);
        break;
      case code.LITERAL:
      case code.TOKENS:
        values = attributes(node, source, text!);
        break;
      case code.MISSING:
        break;
      default:
        throw new Error("Invalid ARIA source instruction.");
    }
    switch (step(code.RESULT, member.kind, Number(source !== code.MISSING))) {
      case code.RETURN_ONE:
        return values[0] ?? null;
      case code.MISSING:
        slot.cached = undefined;
        return null;
      case code.COMPARE: {
        const previous = slot.cached;
        // Never probe an index past the old array's own entries. An inherited
        // index can be an application getter, even on a frozen array.
        let same = step(
          code.COMPARE,
          Number(previous !== undefined),
          Number(previous?.length === values.length),
        );
        for (let i = 0; same && i < values.length; i++) {
          same = step(code.COMPARE, same, Number(previous![i] === values[i]));
        }
        if (step(code.CACHE, Number(previous !== undefined), same) === code.REUSE) return previous;
        const array = new ArrayType<Element>(values.length);
        for (let i = 0; i < values.length; i++) {
          Object.defineProperty(array, i, { value: values[i], enumerable: true });
        }
        slot.cached = Object.freeze(array);
        return slot.cached;
      }
      default:
        throw new Error("Invalid ARIA result instruction.");
    }
  }

  function install(prototype: object, brand: object, member: Member) {
    const { property, attribute, kind } = member;
    function invoke(receiver: unknown, operation: number, input?: unknown) {
      const target: Target | null = idl.implForWrapperWithInterface(receiver, brand);
      let action = step(operation, Number(target !== null), kind);
      if (action === code.TYPE_ERROR) throw new Type("Illegal invocation");
      const values: TreeNode[] = [];
      if (operation === code.SET) action = convert(action, input, values);
      const slot = slotFor(target!, attribute);
      reactions.ceReactionsPreSteps();
      try {
        if (operation === code.GET) return read(target!, member, slot, action);
        write(target!, attribute, slot, action, values);
      } finally {
        reactions.ceReactionsPostSteps();
      }
    }
    const descriptor = Object.getOwnPropertyDescriptor(
      {
        get [property]() {
          return invoke(this, code.GET);
        },
        set [property](input: unknown) {
          invoke(this, code.SET, input);
        },
      },
      property,
    )!;
    Object.setPrototypeOf(descriptor.get!, page.Function.prototype);
    Object.setPrototypeOf(descriptor.set!, page.Function.prototype);
    Object.defineProperty(prototype, property, descriptor);
  }

  for (const member of members) {
    install(page.Element.prototype, element.interfaceDescriptor, member);
    install(page.ElementInternals.prototype, internals.interfaceDescriptor, member);
  }
}
