export type * from "./records";

export type OrderStatus = import("./records").OrderRecord["status"];
export type MetricValue = import("./records").MetricEntry["value"];
