// Clean-room field shape. Accessor calls stay opaque. This file does not
// resolve a message catalog and does not read generated locale modules.
const words = {
  "error.title": () => "Could not load the list",
  "error.retry": () => "Retry",
  "noted.detail": () => "A note is attached.",
  "empty.title": () => "Nothing is waiting",
};

const plain = {
  failed: () => ({
    title: words["error.title"](),
    action: words["error.retry"](),
  }),
  noted: () => ({
    title: words["error.title"](),
    detail: words["noted.detail"](),
    action: words["error.retry"](),
  }),
  empty: () => ({
    title: words["empty.title"](),
  }),
};

const typed = {
  failed: () => ({
    title: words["error.title"](),
    action: words["error.retry"](),
  }),
} satisfies Record<string, () => { title: string; action?: string; detail?: string }>;

const asserted = {
  failed: () => ({
    title: words["error.title"](),
    action: words["error.retry"](),
  }),
} as Record<string, () => { title: string; action?: string }>;

const annotated: Record<string, () => { title: string; action?: string }> = {
  failed: () => ({
    title: words["error.title"](),
    action: words["error.retry"](),
  }),
};

const restored = {
  failed: () => ({
    title: "Kept",
    action: words["error.retry"](),
  }),
};

const late = {
  failed: async () => ({
    title: words["error.title"](),
  }),
};

function pickFactory(flag: boolean) {
  return flag
    ? () => ({ title: words["error.title"]() })
    : () => ({ title: words["empty.title"]() });
}

const branched = {
  failed: pickFactory(true),
};

const mixedLate = {
  failed: async () => ({
    title: words["error.title"](),
  }),
  empty: () => ({
    title: words["empty.title"](),
  }),
};

function PlainStatus({
  kind,
  title,
  detail,
  action,
  caseId,
}: {
  kind: string;
  title?: string;
  detail?: string;
  action?: string;
  caseId: string;
}) {
  const base = plain[kind]();
  const resolvedTitle = title ?? base.title;
  const resolvedDetail = detail ?? base.detail;
  const shown = action === undefined ? base.action : action;
  return (
    <section data-case={caseId}>
      <h1>{resolvedTitle}</h1>
      <p>{resolvedDetail}</p>
      <button type="button">{shown}</button>
    </section>
  );
}

function TypedStatus({
  kind,
  title,
  action,
  caseId,
}: {
  kind: string;
  title?: string;
  action?: string;
  caseId: string;
}) {
  const base = typed[kind]();
  const resolvedTitle = title ?? base.title;
  const shown = action === undefined ? base.action : action;
  return (
    <section data-case={caseId}>
      <h1>{resolvedTitle}</h1>
      <button type="button">{shown}</button>
    </section>
  );
}

export function AssertedStatus({ kind }: { kind: string }) {
  const base = asserted[kind]();
  return <p>{base.title}</p>;
}

export function AnnotatedStatus({ kind }: { kind: string }) {
  const base = annotated[kind]();
  return <p>{base.title}</p>;
}

export function RestoredStatus({ kind }: { kind: string }) {
  const base = restored[kind]();
  return <p>{base.title}</p>;
}

export function Boundaries({ kind }: { kind: string }) {
  const fromAsync = late[kind]();
  const fromBranch = branched[kind]();
  const fromMixed = mixedLate[kind]();
  return (
    <p>
      {kind}
      {fromAsync}
      {fromBranch}
      {fromMixed}
    </p>
  );
}

function Override({ action, caseId }: { action?: any; caseId: string }) {
  const base = plain["failed"]();
  const shown = action === undefined ? base.action : action;
  return (
    <section data-case={caseId}>
      <button type="button">{shown}</button>
    </section>
  );
}

export default function Page() {
  return (
    <main>
      <Override caseId="element" action={<i>element</i>} />
      <Override caseId="callable" action={() => <i>never invoked</i>} />
      <PlainStatus kind="failed" caseId="plain-failed" />
      <PlainStatus kind="noted" caseId="plain-noted" />
      <PlainStatus kind="empty" caseId="plain-empty" />
      <TypedStatus kind="failed" caseId="typed-failed" />
    </main>
  );
}
