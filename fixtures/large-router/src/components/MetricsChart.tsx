import type { MetricEntry, MetricValue } from "@/types";

export function StackedBars({ items }: { items: MetricEntry[] }) {
  let offset = 0;
  const rects = items.map((item) => {
    const y = offset;
    // oxlint-disable-next-line react/immutability
    offset += item.value;
    return { label: item.label, y, height: item.value };
  });

  let inlineOffset = 0;
  return (
    <div className="fixture-panel p-4">
      <h2 className="text-sm font-semibold">Volume distribution</h2>
      <svg width={240} height={120} role="img" aria-label="Stacked metric bars">
        {rects.map((bar) => (
          <rect key={bar.label} x={16} y={bar.y} width={80} height={bar.height} fill="#1d4ed8" />
        ))}
        {items.map((item) => {
          const y = inlineOffset;
          // oxlint-disable-next-line react/immutability
          inlineOffset += item.value;
          return (
            <rect
              key={`${item.label}-inline`}
              x={120}
              y={y}
              width={80}
              height={item.value}
              fill="#64748b"
            />
          );
        })}
      </svg>
    </div>
  );
}

export function SummaryStats({ items }: { items: MetricEntry[] }) {
  let total = 0;
  const values: MetricValue[] = [];
  items.forEach((item) => {
    // oxlint-disable-next-line react/immutability
    total += item.value;
    values.push(item.value);
  });

  return (
    <div className="fixture-panel flex gap-6 p-4 text-sm">
      <span>Total: {total}</span>
      <span>Buckets: {values.length}</span>
    </div>
  );
}
