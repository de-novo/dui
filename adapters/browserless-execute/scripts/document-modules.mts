// Module scripts of the document: inline ones, and those that a script inserts.
import path from "node:path";
import vm from "node:vm";
import { errors, serializeError } from "../host/error-handles.mts";
import { htmlPath, servedMode } from "../host/options.mts";
import { context } from "../host/sandbox.mjs";
import { documentBaseUrl } from "../network/served-resources.mts";
import { moduleAddress } from "./document-import-map.mts";
import type { ScriptOutcome } from "./inserted-scripts.mts";
import {
  asFileUrl,
  asWebUrl,
  instantiateModule,
  linkInlineModule,
  linkModule,
  loadDynamicHtmlModule,
  resolveSpecifier,
} from "./module-graph.mjs";

const documentFile = () => path.resolve(htmlPath!);

export const isModuleScript = (script: Element) =>
  script.getAttribute("type")?.trim().toLowerCase() === "module";

export function instantiateInlineDocumentModule(source: string, index: number | string) {
  return new vm.SourceTextModule(source, {
    context,
    identifier: `${asFileUrl(documentFile())}#inline-module-${index}`,
    initializeImportMeta(meta) {
      meta.url = documentBaseUrl();
      meta.resolve = (specifier: string) => {
        if (servedMode) return moduleAddress(specifier, documentBaseUrl());
        const resolved = resolveSpecifier(specifier, documentFile());
        return /^[a-z]+:/.test(resolved) ? resolved : asWebUrl(resolved);
      };
    },
    importModuleDynamically: async (
      specifier: string,
      _: unknown,
      attributes: NodeJS.Dict<string>,
    ) => loadDynamicHtmlModule(specifier, documentFile(), attributes),
  });
}

let inserted = 0;
async function linkedModule(script: Element, acquired?: vm.Module): Promise<vm.Module> {
  if (acquired) {
    await linkModule(acquired);
    return acquired;
  }
  if (!script.hasAttribute("src")) {
    const mod = instantiateInlineDocumentModule(
      script.textContent ?? "",
      `inserted-${(inserted += 1)}`,
    );
    await linkInlineModule(mod, documentFile());
    return mod;
  }
  const address = new URL(script.getAttribute("src")!, documentBaseUrl());
  const mod = instantiateModule(servedMode ? address.href : address.pathname, null, "dependency");
  await linkModule(mod);
  return mod;
}

/** Runs an inserted module script. A graph that could not be had is a failed fetch, as in a browser. */
export async function runInsertedModule(
  script: Element,
  acquired?: vm.Module,
): Promise<ScriptOutcome> {
  const report = (error: unknown) => errors.push(serializeError(error, { type: "module-error" }));
  let mod: vm.Module;
  try {
    mod = await linkedModule(script, acquired);
  } catch (error) {
    report(error);
    return "failed";
  }
  // The load event does not wait for a top-level await.
  if (mod.status === "linked") mod.evaluate().catch(report);
  return "ran";
}
