// Signing in with the form of the application itself.
import assert from "node:assert/strict";
import test from "node:test";
import { runWorker } from "../test-support/run-worker.mjs";

const FIELDS = `<input type="email" value="ada@example.com"><input type="password" value="demo">`;
const page = (script: string, fields = FIELDS, form = "") =>
  `<!doctype html><html><body><form ${form}>${fields}<button>Sign in</button></form><script>
    const form = document.querySelector('form');
    ${script}
  </script></body></html>`;
const signedIn = (html: string, state: object = {}) =>
  runWorker(html, { state: { ...state, _duiSignIn: true } }).signIn;
const store = `form.addEventListener('submit', (event) => {
  event.preventDefault();
  const [email] = form.elements;
  setTimeout(() => {
    localStorage.setItem('account', JSON.stringify({ email: email.value }));
    sessionStorage.setItem('tab', '1');
    document.cookie = 'seen=yes; path=/';
    location.hash = '#/home';
  }, 400);
});`;

test("the page keeps what its own form stored", () => {
  assert.deepEqual(signedIn(page(`localStorage.setItem('theme', 'dark'); ${store}`)), {
    address: "https://dui.local/",
    filled: true,
    outcome: "stored",
    stored: {
      storage: { account: '{"email":"ada@example.com"}' },
      sessionStorage: { tab: "1" },
      cookies: { seen: "yes" },
    },
  });
});

test("nothing is submitted unless the host asks, and nothing is typed", () => {
  const untouched = runWorker(page(store));
  assert.deepEqual(untouched.signIn, { address: "https://dui.local/", filled: true });
  const empty = page(store, `<input name="user"><input type="password" value="demo">`);
  assert.deepEqual(signedIn(empty), { address: "https://dui.local/", filled: false });
});

test("a sign-in that asks a backend stores nothing", () => {
  const asks = (request: string) => `form.onsubmit = async (event) => {
    event.preventDefault();
    localStorage.setItem('attempt', '1');
    ${request}
    localStorage.setItem('account', 'ada');
  };`;
  for (const [request, asked] of [
    ["await fetch('/api/login', { method: 'POST', body: '{}' });", "POST /api/login"],
    ["await fetch('https://id.example.com/token');", "GET https://id.example.com/token"],
    ["await fetch('/api/login', { method: 'POST' }).catch(() => {});", "POST /api/login"],
    ["const x = new XMLHttpRequest(); x.open('POST', '/api/login'); x.send();", "POST /api/login"],
  ]) {
    const result = signedIn(page(asks(request)));
    assert.equal(result?.outcome, "asks-a-backend", request);
    assert.deepEqual(result?.asked, [asked]);
    assert.equal(result?.stored, undefined);
  }
  const failing = signedIn(page(asks("await fetch('/api/login').catch(() => {});")), {
    environment: { requests: "failed" },
  });
  assert.equal(failing?.outcome, "asks-a-backend");
});

test("a form that the page leaves to the server asks a backend", () => {
  const result = signedIn(page("", FIELDS, `method="post" action="/session"`));
  assert.equal(result?.outcome, "asks-a-backend");
  assert.deepEqual(result?.asked, ["POST /session"]);
});

test("the validation of the page and its disabled button hold", () => {
  const invalid = FIELDS.replace("ada@example.com", "ada");
  assert.equal(signedIn(page(store, invalid))?.outcome, "refused");
  assert.equal(signedIn(page(store, invalid, "novalidate"))?.outcome, "stored");
  const disabled = page(`${store} form.querySelector('button').disabled = true;`);
  assert.equal(signedIn(disabled)?.outcome, "refused");
  const own = page("form.onsubmit = (event) => event.preventDefault();");
  assert.equal(signedIn(own)?.outcome, "stored-nothing");
});

test("a form for a new password, or one of several, is no sign-in form", () => {
  const signUp = FIELDS.replace(
    '<input type="password"',
    '<input autocomplete="new-password" type="password"',
  );
  assert.equal(signedIn(page(store, signUp)), undefined);
  const two = page(store).replace("<script>", `<form>${FIELDS}</form><script>`);
  assert.equal(signedIn(two), undefined);
});
