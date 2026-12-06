import { StackedBars, SummaryStats } from "@/components/MetricsChart";
import type { MetricEntry } from "@/types";

const OVERVIEW_METRICS: MetricEntry[] = [
  { label: "North", value: 28 },
  { label: "Central", value: 36 },
  { label: "South", value: 22 },
];

export function WorkspaceOverviewPage() {
  return (
    <section className="flex flex-col gap-4">
      <h1 className="text-2xl font-semibold">Workspace overview</h1>
      <SummaryStats items={OVERVIEW_METRICS} />
      <StackedBars items={OVERVIEW_METRICS} />
    </section>
  );
}

export function ActivityPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Recent activity</h1>
      <p className="mt-2 text-sm text-slate-600">Latest workspace changes and approvals.</p>
    </section>
  );
}

export function NotificationsPage() {
  return (
    <section className="fixture-panel p-6">
      <h1 className="text-xl font-semibold">Notifications</h1>
      <p className="mt-2 text-sm text-slate-600">Unread system alerts and queue updates.</p>
    </section>
  );
}
