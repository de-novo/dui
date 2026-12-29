//! Signing in with the form of the application itself.
use super::run;
use serde_json::{Value, json};

const FIELDS: &str =
    r#"<input type="email" value="ada@example.com"><input type="password" value="demo">"#;
const STORE: &str = "form.addEventListener('submit', (event) => {
  event.preventDefault();
  const [email] = form.elements;
  setTimeout(() => {
    localStorage.setItem('account', JSON.stringify({ email: email.value }));
    sessionStorage.setItem('tab', '1');
    document.cookie = 'seen=yes; path=/';
    location.hash = '#/home';
  }, 400);
});";

fn page(script: &str, fields: &str, form: &str) -> String {
    format!(
        "<!doctype html><html><body><form {form}>{fields}<button>Sign in</button></form><script>
    const form = document.querySelector('form');
    {script}
  </script></body></html>"
    )
}

/// What the report says of the sign-in, if anything, once the host asked for it.
#[track_caller]
fn signed_in(html: &str, mut state: Value) -> Option<Value> {
    state["_duiSignIn"] = true.into();
    run(html, state).get("signIn").cloned()
}

#[track_caller]
fn outcome(html: &str) -> Value {
    signed_in(html, json!({})).expect("sign-in form")["outcome"].clone()
}

#[test]
fn page_keeps_what_its_own_form_stored() {
    let script = format!("localStorage.setItem('theme', 'dark'); {STORE}");
    assert_eq!(
        signed_in(&page(&script, FIELDS, ""), json!({})),
        Some(json!({
            "address": "https://dui.local/",
            "filled": true,
            "outcome": "stored",
            "stored": {
                "storage": {"account": r#"{"email":"ada@example.com"}"#},
                "sessionStorage": {"tab": "1"},
                "cookies": {"seen": "yes"},
            },
        }))
    );
}

#[test]
fn nothing_is_submitted_unless_the_host_asks_and_nothing_is_typed() {
    let untouched = run(&page(STORE, FIELDS, ""), json!({}));
    assert_eq!(
        untouched["signIn"],
        json!({"address": "https://dui.local/", "filled": true})
    );
    let empty = r#"<input name="user"><input type="password" value="demo">"#;
    assert_eq!(
        signed_in(&page(STORE, empty, ""), json!({})),
        Some(json!({"address": "https://dui.local/", "filled": false}))
    );
}

#[test]
fn sign_in_that_asks_a_backend_stores_nothing() {
    let asks = |request: &str| {
        let script = format!(
            "form.onsubmit = async (event) => {{
    event.preventDefault();
    localStorage.setItem('attempt', '1');
    {request}
    localStorage.setItem('account', 'ada');
  }};"
        );
        page(&script, FIELDS, "")
    };
    for (request, asked) in [
        (
            "await fetch('/api/login', { method: 'POST', body: '{}' });",
            "POST /api/login",
        ),
        (
            "await fetch('https://id.example.com/token');",
            "GET https://id.example.com/token",
        ),
        (
            "await fetch('/api/login', { method: 'POST' }).catch(() => {});",
            "POST /api/login",
        ),
        (
            "const x = new XMLHttpRequest(); x.open('POST', '/api/login'); x.send();",
            "POST /api/login",
        ),
    ] {
        let result = signed_in(&asks(request), json!({})).expect("sign-in form");
        assert_eq!(result["outcome"], "asks-a-backend", "{request}");
        assert_eq!(result["asked"], json!([asked]));
        assert_eq!(result.get("stored"), None);
    }
    let failing = signed_in(
        &asks("await fetch('/api/login').catch(() => {});"),
        json!({"environment": {"requests": "failed"}}),
    );
    assert_eq!(failing.expect("sign-in form")["outcome"], "asks-a-backend");
}

#[test]
fn form_that_the_page_leaves_to_the_server_asks_a_backend() {
    let form = page("", FIELDS, r#"method="post" action="/session""#);
    let result = signed_in(&form, json!({})).expect("sign-in form");
    assert_eq!(result["outcome"], "asks-a-backend");
    assert_eq!(result["asked"], json!(["POST /session"]));
}

#[test]
fn validation_of_the_page_and_its_disabled_button_hold() {
    let invalid = FIELDS.replace("ada@example.com", "ada");
    assert_eq!(outcome(&page(STORE, &invalid, "")), "refused");
    assert_eq!(outcome(&page(STORE, &invalid, "novalidate")), "stored");
    let disabled = format!("{STORE} form.querySelector('button').disabled = true;");
    assert_eq!(outcome(&page(&disabled, FIELDS, "")), "refused");
    let own = "form.onsubmit = (event) => event.preventDefault();";
    assert_eq!(outcome(&page(own, FIELDS, "")), "stored-nothing");
}

#[test]
fn form_for_a_new_password_or_one_of_several_is_no_sign_in_form() {
    let sign_up = FIELDS.replace(
        r#"<input type="password""#,
        r#"<input autocomplete="new-password" type="password""#,
    );
    assert_ne!(sign_up, FIELDS);
    assert_eq!(signed_in(&page(STORE, &sign_up, ""), json!({})), None);
    let two =
        page(STORE, FIELDS, "").replace("<script>", &format!("<form>{FIELDS}</form><script>"));
    assert_eq!(signed_in(&two, json!({})), None);
}
