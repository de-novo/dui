export function seededNodeKeys(next: () => number, note: (name: string) => void): object;
export function noteUnseededObjects(
  replace: (target: object, members: object) => void,
  note: (name: string) => void,
): void;
