// Locale service used by the installed shortcut converter in Node tests.
export function speakerAt(environment?: object): {
  say: (name: string) => unknown;
  targetPlatform?: string;
};
