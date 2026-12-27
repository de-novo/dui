declare module "jsdom/lib/generated/idl/HTMLElement.js" {
  const element: { is(value: unknown): boolean };
  export default element;
}

declare module "jsdom/lib/jsdom/living/helpers/custom-elements.js" {
  const reactions: {
    ceReactionsPreSteps(): void;
    ceReactionsPostSteps(): void;
  };
  export default reactions;
}
