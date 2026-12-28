// Web IDL observes each dictionary getter and its conversion before the next.
// Bridge live values in the generated order even when the native Request
// constructor uses another member order or has extra host-only fields.
import { types } from "node:util";
import { window } from "../../host/sandbox.mjs";
import { bodyHandle } from "../bodies.mts";
import type { Realm } from "./handles.mts";
// @ts-expect-error jsdom does not declare its signal binding.
import signalBinding from "jsdom/lib/generated/idl/AbortSignal.js";
// @ts-expect-error jsdom does not publish its registry types.
import idl from "jsdom/lib/generated/idl/utils.js";
import { blobs as op, putUnits, requestMembers, rules } from "../../worker-rules.mts";

const string = String.prototype.concat;
const { Headers: List, AbortController: Controller } = globalThis;

const aborted = Object.getOwnPropertyDescriptor(AbortSignal.prototype, "aborted")!.get!;
const localAborted = Object.getOwnPropertyDescriptor(window.AbortSignal.prototype, "aborted")!.get!;
const localReason = Object.getOwnPropertyDescriptor(window.AbortSignal.prototype, "reason")!.get!;
const listen = window.EventTarget.prototype.addEventListener;

function signalValue(value: unknown, Type: TypeErrorConstructor) {
  if (value === null) return null;
  if (typeof value !== "object" || types.isProxy(value)) throw new Type("Expected an AbortSignal.");
  // Check the signal's internal slots at this member, before invoking the
  // next getter. Reading a shadowing application property is observable.
  if (!signalBinding.is(value)) {
    try {
      aborted.call(value);
      return value as AbortSignal;
    } catch {
      throw new Type("Expected an AbortSignal.");
    }
  }
  if (idl.wrapperForImpl(idl.implForWrapper(value)) !== value)
    throw new Type("Expected an AbortSignal.");
  const controller = new Controller();
  const abort = () => controller.abort(localReason.call(value));
  if (localAborted.call(value)) abort();
  else listen.call(value, "abort", abort, { once: true });
  return controller.signal;
}

export function nativeInit(
  init: RequestInit | undefined,
  Type: TypeErrorConstructor,
  owner: Realm,
  base: string,
) {
  if (init == null) return undefined;
  if (typeof init !== "object" && typeof init !== "function")
    throw new Type("Expected a request options dictionary.");
  const out = Object.create(null);
  let extract: ReturnType<typeof bodyHandle> | undefined;
  for (const [index, [key, kind]] of requestMembers.entries()) {
    const value = Reflect.get(init, key);
    if (value === undefined) continue;
    switch (kind) {
      case op.HEADER_LIST:
        out[key] = new List(value);
        break;
      case op.SIGNAL_VALUE:
        out[key] = signalValue(value, Type);
        break;
      case op.FLAG_VALUE:
        out[key] = Boolean(value);
        break;
      case op.BODY_VALUE:
        extract = bodyHandle(value);
        break;
      case op.REFERRER_VALUE:
        out[key] = Reflect.apply(string, "", [value]);
        break;
      case op.TEXT_VALUE: {
        const text = Reflect.apply(string, "", [value]);
        putUnits(text);
        if (!rules.dui_request_member(index)) throw new Type("Invalid RequestInit member " + key);
        out[key] = text;
        break;
      }
      case op.OBJECT_VALUE:
        out[key] = value;
        break;
      default:
        throw new Error("Unknown RequestInit binding");
    }
  }
  if (out.referrer) {
    const address = URL.parse(out.referrer, base);
    if (!address) throw new Type("Invalid request referrer.");
    out.referrer =
      owner.job.call(op.REFERRER_ORIGIN, owner.id, 0, 0, address.origin).code === op.OK
        ? address.href
        : "about:client";
  }
  if (extract) out.body = extract();
  return out as RequestInit;
}
