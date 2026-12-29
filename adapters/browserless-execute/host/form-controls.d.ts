declare module "jsdom/lib/jsdom/living/helpers/form-controls.js" {
  const controls: {
    isDisabled(element: HTMLElement): boolean;
    isValidEmailAddress(value: string, multiple?: boolean): boolean;
    sanitizeValueByType(
      input: Parameters<typeof import("./email-input.mts").installEmailInput>[0],
      value: string,
    ): string;
  };
  export default controls;
}
