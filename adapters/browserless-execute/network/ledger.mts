// The record of what the application requested and what answered it. An entry leaves it only when the
// page aborts a request that nothing answered.

export type NetworkFact = {
  workerId?: number;
  bytes?: number;
  opaque?: boolean;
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
export const network: {
  workers?: WorkerRecord[];
  answered: NetworkFact[];
  pending: NetworkFact[];
  failed: NetworkFact[];
} = { answered: [], pending: [], failed: [] };
