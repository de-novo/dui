/** What the host selected for this execution. */
export declare const state: {
  _duiMappedDocument?: { path: string; sha256: string; route?: string };
  archivedRoute?: string;
  media?: Record<string, string>;
  environment?: { requests?: "waiting" | "failed"; resources?: Record<string, unknown> };
  resources?: Record<string, unknown>;
  /** The build has no server of its own: its files are all that answers on its address. */
  _duiStaticFiles?: boolean;
  /** Where the project of a followed page keeps the files that it ships as they are. */
  _duiPublicFolder?: string;
  [name: string]: unknown;
};
/** Every file that the page used, with its digest. */
export declare const artifactReads: Map<string, { kind: string; relative: string; sha256: string }>;
export declare const html: string;
/** Where the files of the build are served, when that is not the root of the address. */
export declare const assetPrefix: string | undefined;
export declare function readArtifact(file: string): Uint8Array;
export declare function readArtifact(file: string, encoding: "utf8", kind: string): string;
export declare function servedContentType(file: string): string | null | undefined;
/** Whether `file` lies in the folder of the page. */
export declare function insideRoot(file: string, base?: string): boolean;
export declare const moduleLoadErrors: WeakMap<object, { role: string; message: string } | null>;
export declare function moduleLoadError(message: string): Error;
export declare function mountedAsset(url: URL): string | null;
export declare const remoteResources: Record<string, import("../remote-rules.mjs").RemoteEntry>;
