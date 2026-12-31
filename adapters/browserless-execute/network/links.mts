import { rules, putUnits, resourceResult, networkRules } from "../worker-rules.mts";
// Link relations: the supported tokens, and preload and prefetch links answered from the build.
import { hostObserver } from "../host/observers.mts";
import { statSync } from "node:fs";
// @ts-expect-error jsdom does not declare its Web IDL registry.
import idlUtils from "jsdom/lib/generated/idl/utils.js";

import { isElement } from "../host/node-type.mts";
import { servedMode } from "../host/options.mts";
import { requestFails } from "../host/page-objects.mts";
import { window } from "../host/sandbox.mjs";
import { scheduleVirtual } from "../time/timer-arguments.mts";
import { network } from "./ledger.mts";
import { crossOriginUrl, resolveLocal } from "./served-resources.mts";

// `relList.supports()` is feature detection, and applications branch on it. jsdom
// supports only `stylesheet` on link and throws for a and area, so code took fallback
// paths the reference engine never takes (a prefetch `fetch` instead of a prefetch link,
// a modulepreload polyfill). The HTML Standard leaves a link's supported tokens to the
// user agent, so these are the reference engine's answers, measured in Chrome 158
// headless (#1488). Other token lists keep jsdom's own validation.
export function installReferenceRelTokens() {
  const tokenListImpl = Object.getPrototypeOf(
    idlUtils.implForWrapper(window.document.createElement("link").relList),
  );
  const validationSteps = tokenListImpl._validationSteps;
  tokenListImpl._validationSteps = function (token: string) {
    const owner = this._element;
    const name = owner?._localName;
    if (
      this._attributeLocalName !== "rel" ||
      owner?._namespaceURI !== "http://www.w3.org/1999/xhtml" ||
      !["link", "a", "area"].includes(name)
    )
      return validationSteps.call(this, token);
    putUnits(token);
    return !!rules.dui_rel_supported(name === "link");
  };
}

// Preload and prefetch links that name a file in the served build load from it. The
// load event is asynchronous, as in a browser, so listeners attached immediately after
// append still observe it. Any other target fires neither event and stays pending in the
// network ledger with its reason: its outcome depends on a server dui does not run.
// Stylesheet links are not handled here: jsdom fetches them through
// `localResourceInterceptor` and fires `load` or `error` from that fetch's outcome.
export function installLinkResources() {
  const resourceObserver = hostObserver(window, (records) => {
    for (const record of records) {
      for (const node of record.addedNodes) {
        if (!isElement(node) || node.localName !== "link") continue;
        putUnits(node.getAttribute("rel") ?? "");
        const kind = networkRules.links[rules.dui_link_kind()];
        if (!kind) continue;
        const href = node.getAttribute("href");
        if (!href) continue;
        const module = kind === "modulepreload";
        putUnits(module ? "" : (node.getAttribute("as") ?? ""));
        const destination = resourceResult(rules.dui_resource_destination(module));
        if (servedMode) putUnits(destination);
        const allowed = !servedMode || Boolean(rules.dui_served_destination());
        const file = allowed ? resolveLocal(href, false, destination) : null;
        let isFile = false;
        try {
          isFile = !!file && statSync(file).isFile();
        } catch {
          isFile = false;
        }
        let url = href;
        try {
          url = new URL(href, window.document.baseURI).href;
        } catch {
          url = href;
        }
        if (requestFails(kind, url)) {
          scheduleVirtual(() => node.dispatchEvent(new window.Event("error")), 0, [], false);
          continue;
        }
        const action = resourceResult(
          rules.dui_resource_link(servedMode, allowed, isFile, !isFile && crossOriginUrl(url)),
        );
        if (action === "local" && file) {
          network.answered.push({ url, type: kind, source: "local-file", file });
          scheduleVirtual(() => node.dispatchEvent(new window.Event("load")), 0, [], false);
          continue;
        }
        network.pending.push({
          url,
          type: kind,
          source: "unavailable",
          reason: action,
        });
      }
    }
  });
  resourceObserver.observe(window.document, { childList: true, subtree: true });
}
