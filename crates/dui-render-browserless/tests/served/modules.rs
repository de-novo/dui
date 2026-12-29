use super::{File, open};

#[test]
fn modules_and_script_order() {
    let cases: &[(&str, &[File<'_>], &[&str])] = &[
        (
            r##"
    <script type="importmap">{"imports": {"word": "/lib/word.js", "lib/": "/lib/"}}</script>
    <script type="module">
      import { word } from 'word';
      say(word); say((await import('lib/late.js')).default); say(import.meta.resolve('word'));
    </script>"##,
            &[
                (
                    "/lib/word.js",
                    "text/javascript",
                    "export const word = \"mapped\";",
                ),
                (
                    "/lib/late.js",
                    "text/javascript",
                    "import { word } from \"word\"; export default word + \" late\";",
                ),
            ],
            &["mapped", "mapped late"],
        ),
        (
            r##"<p>x</p><script type="module">
      import data from '/data.json' with { type: 'json' };
      import sheet from '/page.css' with { type: 'css' };
      say(data.list.length); say(data instanceof Object); say(sheet instanceof CSSStyleSheet);
      document.adoptedStyleSheets = [sheet];
      say(getComputedStyle(document.querySelector('p')).color);
      const late = await import('/data.json', { with: { type: 'json' } });
      say(late.default === data);
    </script>"##,
            &[
                ("/data.json", "application/json", "{\"list\":[1,2]}"),
                ("/page.css", "text/css", "p { color: rgb(1, 2, 3) }"),
            ],
            &["2", "true", "true", "rgb(1, 2, 3)", "true"],
        ),
        (
            r##"<script type="module">
      for (const load of [() => import('/page'), () => import('/data.json')]) {
        try { await load(); say('loaded'); } catch { say('refused'); }
      }
    </script>"##,
            &[
                ("/page", "text/html", "<!doctype html>"),
                ("/data.json", "application/json", "1"),
            ],
            &["refused", "refused"],
        ),
        (
            r##"<script>
      const add = (src, type = '') => {
        const script = document.createElement('script');
        script.type = type; script.src = src;
        script.onload = () => say('load ' + src); script.onerror = () => say('error ' + src);
        document.head.append(script);
      };
      add('/classic.js'); add('/module.js', 'module'); add('/missing.js'); add('/broken.js', 'module');
      say('added');
      Promise.resolve().then(() => say('microtask'));
    </script>"##,
            &[
                (
                    "/classic.js",
                    "text/javascript",
                    "say(\"classic \" + document.currentScript.getAttribute(\"src\"));",
                ),
                (
                    "/module.js",
                    "text/javascript",
                    "import \"/part.js\"; say(\"module \" + document.currentScript);",
                ),
                ("/part.js", "text/javascript", "say(\"part\");"),
                (
                    "/broken.js",
                    "text/javascript",
                    "import \"/nowhere.js\"; say(\"never\");",
                ),
            ],
            &[
                "added",
                "microtask",
                "classic /classic.js",
                "load /classic.js",
                "part",
                "module null",
                "load /module.js",
                "error /missing.js",
                "error /broken.js",
            ],
        ),
        (
            r##"<script id="one">
      const name = () => document.currentScript?.id ?? 'none';
      say(name());
      Promise.resolve().then(() => say(name())).then(() => say(name()));
      setTimeout(() => say(name()));
    </script><script id="two">say(name());</script>"##,
            &[],
            &["one", "one", "one", "two", "none"],
        ),
    ];
    for (body, files, expected) in cases {
        let page=[r#"<!doctype html><body><script>
            const say = (word) => document.body.append(Object.assign(document.createElement('i'), { textContent: word }));
        </script>"#,body].concat();
        let (report, asked) = open(&page, files, None);
        let words: Vec<_> = report["html"]
            .as_str()
            .expect("page")
            .split("<i>")
            .skip(1)
            .map(|v| v.split_once("</i>").expect("word").0)
            .collect();
        if expected.first() == Some(&"mapped") {
            assert_eq!(&words[..2], *expected);
            assert!(words[2].starts_with("http:") && words[2].ends_with("/lib/word.js"));
            assert_eq!(asked.iter().filter(|v| *v == "/lib/word.js").count(), 1);
        } else {
            assert_eq!(words, *expected, "{body} {}", report["errors"]);
        }
    }
}
