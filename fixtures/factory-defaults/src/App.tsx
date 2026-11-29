const defaults = {
  failed: () => ({
    title: "Could not load the list",
    detail: "The request did not finish.",
    action: <button type="button">Retry</button>,
  }),
  empty: () => ({
    title: "Nothing is waiting",
    detail: "There are no rows in this view.",
  }),
} as const;

function Status({
  kind,
  title,
  detail,
  action,
  caseId,
}: {
  kind: string;
  title?: string;
  detail?: string;
  action?: any;
  caseId: string;
}) {
  const base = defaults[kind]();
  const resolvedTitle = title ?? base.title;
  const resolvedDetail = detail ?? base.detail;
  const shownAction = action ?? base.action;
  return (
    <section data-case={caseId}>
      <h1>{resolvedTitle}</h1>
      <p>{resolvedDetail}</p>
      {shownAction}
    </section>
  );
}

export default function Page() {
  return (
    <main>
      <Status kind="failed" caseId="fallback" />
      <Status
        kind="failed"
        caseId="explicit"
        title="Custom title"
        detail="Custom detail"
        action={<button type="button">Open</button>}
      />
      <Status kind="empty" caseId="empty" />
    </main>
  );
}
