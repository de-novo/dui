// The sign-in form of the application itself. The worker says whether the page ends at one that is
// filled in as it stands, and submits it once when the host asks for that. It types nothing, so an
// empty form stays what it is; and it answers nothing, so a sign-in that asks a backend has no result.
import { state } from "../host/artifacts.mjs";
import { window } from "../host/sandbox.mjs";
import { pageAddress } from "../document/address-reads.mts";
import { network, type NetworkFact } from "../network/ledger.mts";
import { signInAttempt } from "../network/sign-in-attempt.mts";
import { storedEntries, type StoredEntries } from "../storage/web-storage.mjs";
import { settleAgain } from "../time/time-states.mts";
import { settleDocument, type Progress } from "./replay-observations.mts";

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

// The states of an input that take text from the keyboard (HTML, 4.10.5.1).
const TEXT_TYPES = new Set(["text", "email", "tel", "url", "password", "number", "search"]);

function textFields(form: HTMLFormElement): HTMLInputElement[] {
  return [...form.elements].filter(
    (field): field is HTMLInputElement =>
      field instanceof window.HTMLInputElement && TEXT_TYPES.has(field.type) && !field.disabled,
  );
}

/** The one form that asks for a password that exists: a new one is asked for by another form. */
function signInForm(): HTMLFormElement | null {
  const forms = [...window.document.forms].filter((form) => {
    const passwords = textFields(form).filter((field) => field.type === "password");
    return (
      passwords.length > 0 &&
      !passwords.some((field) => field.autocomplete.split(" ").includes("new-password")) &&
      !form.closest("[hidden], [inert]")
    );
  });
  return forms.length === 1 ? forms[0] : null;
}

const isFilled = (form: HTMLFormElement) => textFields(form).every((field) => field.value !== "");

let attempted: SignIn | null = null;

/** What the page shows of a sign-in, or what came of submitting it. */
export function signInReport(): SignIn | undefined {
  if (attempted) return attempted;
  const form = signInForm();
  return form ? { address: pageAddress().href, filled: isFilled(form) } : undefined;
}

/** Submits the form as its own button does. Returns how the page took it. */
function submit(form: HTMLFormElement): "handled" | "refused" | "sent" {
  const button = [...form.elements].find(
    (field): field is HTMLButtonElement | HTMLInputElement =>
      (field instanceof window.HTMLButtonElement || field instanceof window.HTMLInputElement) &&
      field.type === "submit",
  );
  if (button?.disabled) return "refused";
  let submitted: Event | null = null;
  window.addEventListener("submit", (event) => (submitted = event), { capture: true, once: true });
  if (button) form.requestSubmit(button);
  else form.requestSubmit();
  if (!submitted) return "refused";
  // A page that does not take the event over leaves the form to the server.
  return (submitted as Event).defaultPrevented ? "handled" : "sent";
}

// What a page tells or asks a backend with. The images, styles and scripts of the page behind the
// login are no part of signing in.
const BACKEND_TYPES = new Set([
  "fetch",
  "XMLHttpRequest",
  "WebSocket",
  "EventSource",
  "sendBeacon",
]);
const unanswered = () =>
  [...network.pending, ...network.failed].filter((fact) => BACKEND_TYPES.has(fact.type));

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
  if (taken === "handled") await settleDocument(progress);
  const asked = unanswered().filter((fact) => !earlier.has(fact));
  const stored = added(before, storedEntries());
  if (taken === "refused") attempt.outcome = "refused";
  else if (taken === "sent" || asked.length > 0) {
    attempt.outcome = "asks-a-backend";
    const sent = { url: form.action, method: form.method.toUpperCase(), type: "form" };
    attempt.asked = [...new Set((taken === "sent" ? [sent] : asked).map(nameOf))].sort();
  } else if (Object.values(stored).every((entries) => Object.keys(entries).length === 0)) {
    attempt.outcome = "stored-nothing";
  } else {
    attempt.outcome = "stored";
    attempt.stored = stored;
  }
  attempted = attempt;
}
