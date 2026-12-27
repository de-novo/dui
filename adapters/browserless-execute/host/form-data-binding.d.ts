declare module "jsdom/lib/generated/idl/FormData.js" {
  const data: {
    is(value: unknown): value is FormData;
    create(page: Window, args: [object, object | null]): FormData;
    setup(wrapper: object, page: Window): FormData;
  };
  export default data;
}

declare module "jsdom/lib/generated/idl/Event.js" {
  const event: {
    setup(
      wrapper: object,
      page: Window,
      args: [string, EventInit],
      options: { isTrusted: boolean },
    ): Event;
  };
  export default event;
}

declare module "jsdom/lib/generated/idl/HTMLFormElement.js" {
  const form: { is(value: unknown): boolean };
  export default form;
}

declare module "jsdom/lib/generated/idl/HTMLSelectElement.js" {
  const select: { isImpl(value: unknown): boolean };
  export default select;
}

declare module "jsdom/lib/generated/idl/SVGElement.js" {
  const svg: { is(value: unknown): boolean };
  export default svg;
}

declare module "jsdom/lib/generated/idl/Document.js" {
  const document: { is(value: unknown): boolean };
  export default document;
}

declare module "jsdom/lib/jsdom/living/helpers/create-event-accessor.js" {
  const handlers: {
    getCurrentEventHandlerValue(target: object, name: string): ((event: object) => unknown) | null;
  };
  export default handlers;
}

declare module "jsdom/lib/jsdom/living/nodes/HTMLElement-impl.js" {
  const html: { implementation: { prototype: object } };
  export default html;
}

declare module "jsdom/lib/jsdom/living/nodes/SVGElement-impl.js" {
  const svg: { implementation: { prototype: object } };
  export default svg;
}
