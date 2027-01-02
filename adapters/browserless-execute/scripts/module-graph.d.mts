import type vm from "node:vm";
interface ModuleRecord {
  mod: vm.Module;
  dependencies: Map<string, vm.Module>;
}
export declare const moduleCache: Map<string, ModuleRecord>;
export declare function requestKey(specifier: string, attributes: NodeJS.Dict<string>): string;
export declare function registerModule(file: string, mod: vm.Module): ModuleRecord;
export declare function finishDynamicModule(mod: vm.Module): Promise<vm.Module>;
import type { ModuleType } from "./module-types.mts";
export declare function asFileUrl(file: string): string;
export declare function asWebUrl(file: string): string;
export declare function resolveSpecifier(
  specifier: string,
  referrerFile: string | null,
  role?: string,
  type?: ModuleType,
): string;
export declare function instantiateModule(
  specifier: string,
  referrerFile?: string | null,
  role?: string,
  type?: ModuleType,
): vm.Module;
export declare function linkModule(mod: vm.Module): Promise<vm.Module>;
export declare function linkInlineModule(mod: vm.Module, referrerFile: string): Promise<void>;
export declare function loadDynamicHtmlModule(
  specifier: string,
  htmlFile: string,
  attributes?: NodeJS.Dict<string>,
): Promise<vm.Module>;
