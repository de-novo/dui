export const boxLookups: ({ element: Element; xpath: string } | null)[];
export const priorLookupIndex: number;
export function forgetLookups(isKept: (index: number) => boolean): void;
