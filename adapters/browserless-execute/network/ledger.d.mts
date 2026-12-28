export type NetworkFact = {
  workerId?: number;
  url: string;
  type: string;
  method?: string;
  status?: number;
  source?: string;
  reason?: string;
  provenance?: string;
  file?: string;
  sha256?: string;
  finalUrl?: string;
};
export type WorkerRecord = {
  id: number;
  url: string;
  type: "classic" | "module";
  name: string;
  status: string;
  received: number;
  sent: number;
  errors: number;
};
export declare const network: {
  workers?: WorkerRecord[];
  answered: NetworkFact[];
  pending: NetworkFact[];
  failed: NetworkFact[];
};
