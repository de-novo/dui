type Entry = {
  script: HTMLScriptElement | null;
  kind: string;
  scheduling: string;
  external: boolean;
  inlineSource: string | null;
  moduleSrc: string | null;
  moduleIndex: number;
};
export type LifecyclePlan = {
  entries: Entry[];
  overrideEntry: Entry | null;
  skipDocumentModules: boolean;
};
export declare function documentLifecyclePlan(): LifecyclePlan | null;
export declare function executeDocumentLifecycle(plan: LifecyclePlan): Promise<void>;
