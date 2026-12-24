export type NetworkFact = { url: string; type: string; source?: string; reason?: string };
export declare const network: {
  answered: NetworkFact[];
  pending: NetworkFact[];
  failed: NetworkFact[];
};
