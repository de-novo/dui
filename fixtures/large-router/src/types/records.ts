export interface OrderRecord {
  id: string;
  status: "open" | "completed" | "returned";
  total: number;
}

export interface MetricEntry {
  label: string;
  value: number;
}
