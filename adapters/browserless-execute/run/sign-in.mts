// The sign-in form of the application itself. The worker says whether the page ends at one that is
// filled in as it stands, and submits it once when the host asks for that. It types nothing, so an
// empty form stays what it is; and it answers nothing, so a sign-in that asks a backend has no result.
// Rust decides which form signs in and what came of it. Values and stored entries stay here.
import { state } from "../host/artifacts.mjs";
import { window } from "../host/sandbox.mjs";
import { pageAddress } from "../document/address-reads.mts";
import { network, type NetworkFact } from "../network/ledger.mts";
import { signInAttempt } from "../network/sign-in-attempt.mts";
import { storedEntries, type StoredEntries } from "../storage/web-storage.mjs";
import { settleAgain } from "../time/time-states.mts";
import { page, putUnits, rules } from "../worker-rules.mts";
import { settleDocument, type Progress } from "./replay-observations.mts";

const op = page.signIn;

type Outcome =
  | "stored"
  | "stored-nothing"
  /** The page's own validation, or its disabled button, does not let a user through. */
  | "refused"
  | "asks-a-backend";
export type SignIn = {
  /** Where the page shows the form. */
  address: string;
  /** Whether a user could submit it without typing. */
  filled: boolean;
  outcome?: Outcome;
  /** The requests that nothing answered. */
  asked?: string[];
  stored?: StoredEntries;
};

/** The type of a field that takes text, or that it is none. */
function fieldKind(field: Element): number {
  if (!(field instanceof window.HTMLInputElement)) return op.NO_TEXT;
  const { type, disabled } = field;
  putUnits(type);
  return rules.dui_sign_field(disabled);
}

/** The one form that asks for a password that exists: a new one is asked for by another form. */
function signInForm(): HTMLFormElement | null {
  const forms = [...window.document.forms];
  rules.dui_sign_begin();
  for (const form of forms) {
    for (const field of form.elements) {
      if (fieldKind(field) !== op.PASSWORD) continue;
      putUnits((field as HTMLInputElement).autocomplete);
      rules.dui_sign_password();
    }
    rules.dui_sign_form(!!rules.dui_sign_asks() && !form.closest("[hidden], [inert]"));
  }
  return forms[rules.dui_sign_only()] ?? null;
}

const isFilled = (form: HTMLFormElement) =>
  [...form.elements].every(
    (field) => fieldKind(field) === op.NO_TEXT || (field as HTMLInputElement).value !== "",
  );

let attempted: SignIn | null = null;

/** What the page shows of a sign-in, or what came of submitting it. */
export function signInReport(): SignIn | undefined {
  if (attempted) return attempted;
  const form = signInForm();
  return form ? { address: pageAddress().href, filled: isFilled(form) } : undefined;
}

/** Submits the form as its own button does. Returns how the page took it. */
function submit(form: HTMLFormElement): number {
  const button = [...form.elements].find(
    (field): field is HTMLButtonElement | HTMLInputElement =>
      (field instanceof window.HTMLButtonElement || field instanceof window.HTMLInputElement) &&
      field.type === "submit",
  );
  if (button?.disabled) return op.REFUSED;
  let submitted: Event | null = null;
  window.addEventListener("submit", (event) => (submitted = event), { capture: true, once: true });
  if (button) form.requestSubmit(button);
  else form.requestSubmit();
  const event = submitted as Event | null;
  return rules.dui_sign_taken(!!event, !!event?.defaultPrevented);
}

const unanswered = () =>
  [...network.pending, ...network.failed].filter((fact) => {
    putUnits(fact.type);
    return !!rules.dui_sign_backend();
  });

const nameOf = ({ method, url }: NetworkFact) => {
  const { origin, pathname } = new URL(url, window.document.baseURI);
  return `${method ?? "GET"} ${origin === window.location.origin ? "" : origin}${pathname}`;
};

function added(before: StoredEntries, after: StoredEntries): StoredEntries {
  const changed = (area: keyof StoredEntries) =>
    Object.fromEntries(
      Object.entries(after[area]).filter(([key, value]) => before[area][key] !== value),
    );
  return {
    storage: changed("storage"),
    sessionStorage: changed("sessionStorage"),
    cookies: changed("cookies"),
  };
}

/** Submits the form of the settled page once, when the host asked for it and it is filled in. */
export async function signIn(progress: Progress) {
  if (state._duiSignIn !== true) return;
  const form = signInForm();
  if (!form || !isFilled(form)) return;
  const attempt: SignIn = { address: pageAddress().href, filled: true };
  const earlier = new Set(unanswered());
  const before = storedEntries();
  signInAttempt.running = true;
  settleAgain();
  const taken = submit(form);
  if (taken === op.HANDLED) await settleDocument(progress);
  const asked = unanswered().filter((fact) => !earlier.has(fact));
  const stored = added(before, storedEntries());
  const hasStored = Object.values(stored).some((entries) => Object.keys(entries).length > 0);
  const outcome = page.outcomes[rules.dui_sign_outcome(taken, asked.length > 0, hasStored)];
  attempt.outcome = outcome as Outcome;
  if (outcome === "asks-a-backend") {
    const sent = { url: form.action, method: form.method.toUpperCase(), type: "form" };
    attempt.asked = [...new Set((taken === op.SENT ? [sent] : asked).map(nameOf))].sort();
  } else if (outcome === "stored") attempt.stored = stored;
  attempted = attempt;
}
