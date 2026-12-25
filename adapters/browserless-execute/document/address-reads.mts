// Which parts of its address the page reads. A page that asks for the fragment and never for the
// path cannot tell its routes apart at their plain addresses.
// @ts-expect-error jsdom ships no types for the objects behind its wrappers.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
import { window } from "../host/sandbox.mjs";

const read = { hash: false, pathname: false };

/** Notes the reads of `location` from now on. The worker itself takes the address of `pageAddress`. */
export function noteAddressReads(page: Window = window) {
  const location = Object.getPrototypeOf(idlUtils.implForWrapper(page.location));
  for (const part of ["hash", "pathname"] as const) {
    const own = Object.getOwnPropertyDescriptor(location, part);
    if (!own?.get) continue;
    const { get } = own;
    Object.defineProperty(location, part, {
      ...own,
      get() {
        read[part] = true;
        return get.call(this);
      },
    });
  }
}

/** The address of the page and its parts, for the worker: not a read of the page. */
export function pageAddress(page: Window = window) {
  const { href, pathname, search, hash } = new URL(page.location.href);
  return { href, pathname, search, hash };
}

export function addressReads() {
  return { ...read };
}
