// Only an observed result unwraps. A string describes unexecuted source.
export function returned<T>(
  value: T,
): T extends { result: infer R } ? R : T extends string ? undefined : T;
