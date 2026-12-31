use super::*;

#[test]
fn links_are_the_local_screens_of_a_page() {
    let reading = json!({"location":"http://127.0.0.1:4000/start?x=1","links":[
        "http://127.0.0.1:4000/b?q=1#top", "http://127.0.0.1:4000/a", "http://127.0.0.1:4000/a",
        "http://127.0.0.1:4000/empty?#", "http://127.0.0.1:4000/v1.2/notes",
        "http://127.0.0.1:4000/file.PDF", "http://127.0.0.1:4000/app.js?v=1", "http://127.0.0.1:4000/a.woff2",
        "http://127.0.0.1:4000//other", "http://127.0.0.1:4001/port", "https://127.0.0.1:4000/scheme",
        "http://example.com/", "mailto:a@example.com", "not an address", null,
    ]});
    assert_eq!(
        screen_paths(&reading),
        ["/a", "/b?q=1#top", "/empty", "/v1.2/notes"]
    );
    assert!(screen_paths(&Value::Null).is_empty());
}

#[test]
fn only_safe_menus_open_and_never_more_than_the_limit() {
    let menu = |blocked: bool, shown: &str, label: Value, text: &str| json!({"blocked":blocked,"shown":shown,"ariaLabel":label,"text":text});
    let reading = json!({"disclosures":[
        menu(false, "Reports", Value::Null, "Reports"),
        menu(true, "Blocked", Value::Null, ""),
        menu(false, "Sign Out", Value::Null, ""),
        menu(false, "", json!("Delete all"), ""),
        menu(false, "", Value::Null, "설정 초기화"),
        menu(false, "Undeleted", Value::Null, ""),
        menu(false, "", Value::Null, ""),
    ]});
    assert_eq!(safe_disclosures(&reading), [0, 5, 6]);
    let many = json!({"disclosures":vec![menu(false, "More", Value::Null, ""); 30]});
    assert_eq!(safe_disclosures(&many).len(), MAX_DISCLOSURES);
}

fn button() -> Value {
    json!({"tag":"BUTTON","role":null,"ariaLabel":null,"shown":"  Save\n all ","rect":{"x":0.5,"y":-0.5,"width":10.4,"height":20},
        "excluded":false,"tabIndex":0,"visible":true,"outlineStyle":"none","outlineWidth":"3px","boxShadow":"none","wrappers":[]})
}

#[test]
fn keyboard_targets_are_the_reachable_controls() {
    let mut reading = vec![button()];
    for (key, value) in [
        ("excluded", json!(true)),
        ("tabIndex", json!(-1)),
        ("visible", json!(false)),
        ("rect", json!({"x":0,"y":0,"width":0,"height":20})),
    ] {
        let mut hidden = button();
        hidden[key] = value;
        reading.push(hidden);
    }
    assert_eq!(
        keyboard_targets(&json!(reading)),
        json!([{"tag":"button","label":"Save all","rect":{"x":1,"y":0,"width":10,"height":20}}])
    );
    assert_eq!(keyboard_targets(&Value::Null), Value::Null);
    let mut named = button();
    named["role"] = "switch".into();
    named["ariaLabel"] = "가".repeat(61).into();
    let target = &keyboard_targets(&json!([named]))[0];
    assert_eq!(target["role"], "switch");
    assert_eq!(target["label"], "가".repeat(60));
}

#[test]
fn a_focus_stop_names_what_paints_its_indicator() {
    let wrapper = |style: &str, within: bool| json!({"outlineStyle":style,"outlineWidth":"1px","focusWithin":within});
    let plain = wrapper("none", true);
    for (changes, indicator) in [
        (json!({}), ""),
        (json!({"outlineStyle":"solid"}), "outline"),
        (
            json!({"outlineStyle":"auto","outlineWidth":"0px"}),
            "outline",
        ),
        (json!({"outlineStyle":"solid","outlineWidth":"0px"}), ""),
        (
            json!({"boxShadow":"rgb(0, 0, 0) 0px 0px 0px 2px"}),
            "box-shadow",
        ),
        (
            json!({"wrappers":[plain, plain, plain, wrapper("solid", true)]}),
            "outline on a :focus-within wrapper",
        ),
        (
            json!({"wrappers":[wrapper("solid", false), wrapper("solid", true)]}),
            "",
        ),
        (
            json!({"wrappers":[plain, plain, plain, plain, wrapper("solid", true)]}),
            "",
        ),
    ] {
        let mut reading = button();
        for (key, value) in changes.as_object().expect("changes") {
            reading[key] = value.clone();
        }
        let stop = focus_stop(&reading);
        assert_eq!(stop["indicator"], indicator, "{changes}");
        assert_eq!(stop["focusVisible"], !indicator.is_empty(), "{changes}");
        assert_eq!(stop["label"], "Save all");
    }
    assert_eq!(focus_stop(&Value::Null), Value::Null);
}

fn overflowing() -> Value {
    json!({"testId":null,"escapedId":"","path":[{"name":"p","twins":2,"place":2},{"name":"main","twins":1,"place":1}],
        "text":" long text ","textOverflow":"clip","overflowY":"visible",
        "scrollWidth":120,"clientWidth":100,"scrollHeight":20,"clientHeight":20})
}

#[test]
fn a_locale_audit_lists_text_that_its_box_cuts_off() {
    let audit = |texts: Value| {
        locale_audit(
            &json!({"direction":"rtl","language":"","missingKeys":["b","a","b"],"texts":texts}),
        )
    };
    assert_eq!(
        audit(json!([overflowing(), overflowing()])),
        json!({"documentDir":"rtl","htmlLang":null,"runtimeMissingKeys":["a","b"],"overflows":[
            {"selector":"main > p:nth-of-type(2)","text":"long text","scrollWidth":120,"clientWidth":100,"scrollHeight":20,"clientHeight":20},
        ]})
    );
    let tall = json!({"scrollWidth":100,"scrollHeight":40,"overflowY":"hidden"});
    for (changes, count) in [
        (json!({"textOverflow":"ellipsis"}), 0),
        (json!({"scrollWidth":101}), 0),
        (json!({"clientWidth":0}), 0),
        (json!({"scrollWidth":100,"scrollHeight":40}), 0),
        (tall, 1),
        (json!({"testId":"a\"b"}), 1),
        (json!({"escapedId":"\\31 a"}), 1),
    ] {
        let mut element = overflowing();
        for (key, value) in changes.as_object().expect("changes") {
            element[key] = value.clone();
        }
        let found = audit(json!([element]));
        assert_eq!(rows(&found, "overflows").len(), count, "{changes}");
        let selector = &found["overflows"][0]["selector"];
        if changes.get("testId").is_some() {
            assert_eq!(selector, r#"[data-testid="a\"b"]"#);
        } else if changes.get("escapedId").is_some() {
            assert_eq!(selector, "#\\31 a");
        }
    }
    assert_eq!(locale_audit(&Value::Null), Value::Null);
}

/// Exercise the embedded page runtime. A page can replace click itself and throw synchronously.
#[test]
fn one_guarded_menu_does_not_lose_other_links_or_prevent_cleanup() {
    let script = r#"
const { JSDOM } = require("jsdom");
const runtime = require("node:fs").readFileSync(process.argv[1], "utf8");
async function exercise(failure) {
    const item = '<button aria-expanded="false">More</button>';
    const { window } = new JSDOM('<nav>' + item.repeat(3) + '</nav>', {
        url: 'https://example.test/', pretendToBeVisual: true, runScripts: 'outside-only',
    });
    try {
        window.eval(runtime);
        const buttons = [...window.document.querySelectorAll('button')];
        const clicks = [];
        buttons.forEach((button, index) => {
            button.click = () => {
                const open = button.getAttribute('aria-expanded') === 'true';
                clicks.push(index);
                if (index === 1 && failure === (open ? 'close' : 'open')) throw Error('guarded');
                button.setAttribute('aria-expanded', String(!open));
                if (open) button.nextElementSibling.remove();
                else button.insertAdjacentHTML('afterend', '<a href="/page' + index + '">Read</a>');
            };
        });
        const page = window.__duiRuntime;
        page.navigation('main a');
        const reading = await page.openNavigation('main a', [0, 1, 2]);
        return { reading, clicks, expanded: buttons.map(b => b.getAttribute('aria-expanded')) };
    } finally {
        window.close();
    }
}
Promise.all(['open', 'close'].map(exercise)).then(rows => console.log(JSON.stringify(rows)));
"#;
    let result = std::process::Command::new("node")
        .args([
            "-e",
            script,
            concat!(env!("OUT_DIR"), "/browser/runtime.js"),
        ])
        .output()
        .expect("run the page runtime");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let rows: Value = serde_json::from_slice(&result.stdout).expect("menu observations");
    assert_eq!(screen_paths(&rows[0]["reading"]), ["/page0", "/page2"]);
    assert_eq!(rows[0]["clicks"], json!([0, 1, 2, 2, 0]));
    assert_eq!(rows[0]["expanded"], json!(["false", "false", "false"]));
    assert_eq!(
        screen_paths(&rows[1]["reading"]),
        ["/page0", "/page1", "/page2"]
    );
    assert_eq!(rows[1]["clicks"], json!([0, 1, 2, 2, 1, 0]));
    assert_eq!(rows[1]["expanded"], json!(["false", "true", "false"]));
}
