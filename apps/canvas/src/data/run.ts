import type { Comparison } from "./comparison.ts";

export type Run = {
  key: string;
  projectId: string;
  project: string;
  branch: string | null;
  version: string;
  comparison?: Comparison;
  comparisonOnly?: boolean;
  diffWith?: string[];
  responsiveAvailable?: boolean;
  liveAvailable?: boolean;
};
