// jsdom exports these Web IDL installers without type declarations.
declare module "jsdom/lib/generated/idl/EventTarget.js" {
  const binding: {
    install(global: object, names: string[]): void;
    setup(wrapper: object, global: object): void;
  };
  export default binding;
}
declare module "jsdom/lib/generated/idl/Event.js" {
  const binding: { install(global: object, names: string[]): void };
  export default binding;
}
declare module "jsdom/lib/generated/idl/MessageEvent.js" {
  const binding: { install(global: object, names: string[]): void };
  export default binding;
}
declare module "jsdom/lib/generated/idl/DOMException.js" {
  const binding: {
    install(global: object, names: string[]): void;
    is(value: object): boolean;
    setup(target: object, global: object, args: unknown[]): void;
  };
  export default binding;
}
