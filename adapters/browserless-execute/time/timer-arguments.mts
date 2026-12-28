// Web IDL numeric conversion must use the caller's realm, including the
// original TypeError and the observable valueOf / toString calls.
export function timerArguments(realm: Pick<typeof globalThis, "Int32Array" | "Uint32Array">) {
  const signed = realm.Int32Array.of.bind(realm.Int32Array);
  const unsigned = realm.Uint32Array.of.bind(realm.Uint32Array);
  return {
    timerLong: (value: number) => signed(value)[0],
    frameHandle: (value: number) => unsigned(value)[0],
  };
}
