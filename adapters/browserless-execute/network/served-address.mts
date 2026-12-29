// Which address `localhost` means. The name has two, and each can have a server of its own, so every
// request goes to the one that the document came from. A connection then has nothing to choose:
// Node gives the first of two addresses a quarter of a second, and a page that works that long at
// its start would lose the connection it has.
import dns from "node:dns";
import { putUnits, rules } from "../worker-rules.mts";
import { servedAddress } from "../host/options.mts";

type Found = (error: Error | null, address: unknown, family?: number) => void;

/** Has this process look `localhost` up as the address of the server. */
export function pinLocalhost() {
  if (!servedAddress) return;
  const lookup = dns.lookup as (host: string, options: unknown, found: Found) => void;
  putUnits(servedAddress);
  const family = rules.dui_resource_family();
  const pinned = (host: string, options: { all?: boolean } | Found, found?: Found) => {
    if (host !== "localhost") return lookup(host, options, found!);
    const [answer, all] =
      typeof options === "function" ? [options, false] : [found!, options?.all === true];
    process.nextTick(() =>
      all
        ? answer(null, [{ address: servedAddress, family }])
        : answer(null, servedAddress, family),
    );
  };
  dns.lookup = pinned as unknown as typeof dns.lookup;
}

/** Whether two host names of URLs on this computer lead to the same server at one port. */
export function sameAddress(one: string, other: string): boolean {
  putUnits(
    servedAddress == null ? [one, other].join("\0") : [one, other, servedAddress].join("\0"),
  );
  return Boolean(rules.dui_resource_address());
}
