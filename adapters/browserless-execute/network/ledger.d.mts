export type NetworkFact = {
  url: string;
  type: string;
  method?: string;
  source?: string;
  reason?: string;
  provenance?: string;
  file?: string;
  sha256?: string;
  finalUrl?: string;
};
export declare const network: {
  answered: NetworkFact[];
  pending: NetworkFact[];
  failed: NetworkFact[];
};
