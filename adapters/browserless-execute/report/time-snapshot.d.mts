import type { deliverTimers } from "../time/delivery-host.mts";

export function drainVirtualTimers(limit: number): ReturnType<typeof deliverTimers>;
