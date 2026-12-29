declare module "jsdom/lib/jsdom/living/helpers/focusing.js" {
  export interface FocusDocument {
    readonly _lastFocusedElement: object | null;
    readonly _isDestroyed: boolean;
  }
  const focusing: { focusFixup(document: FocusDocument): void };
  export default focusing;
}
