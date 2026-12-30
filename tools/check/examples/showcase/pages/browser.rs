//! Check the built pages in Chrome: their layout at every breakpoint, their languages and themes,
//! their links, and the scroll story of the landing page. Chrome only measures; Rust decides.
use super::{list, server, string, text};
use crate::{Result, chrome::Page};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    path::Path,
    time::{Duration, Instant},
};
use url::Url;

/// The served pages. `demo` tells whether the demo lies beside them.
#[derive(Clone, Copy)]
pub(super) struct Site<'a> {
    pub base: &'a str,
    pub root: &'a Path,
    pub demo: bool,
}

pub(super) fn navigate(page: &mut Page<'_>, url: &str, [width, height]: [u32; 2]) -> Result {
    page.call(
        "Emulation.setFocusEmulationEnabled",
        json!({"enabled":true}),
    )?;
    page.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":width,"height":height,"deviceScaleFactor":1,"mobile":false}),
    )?;
    let nav = page.call("Page.navigate", json!({"url":url}))?;
    ensure!(
        nav["errorText"].is_null(),
        "Navigation failed {url}: {}",
        nav["errorText"]
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if page.evaluate(&format!(
            "location.href==={} && document.readyState==='complete'",
            json!(url)
        ))? == true
        {
            return Ok(());
        }
        ensure!(Instant::now() < deadline, "Navigation timeout {url}");
        page.wait(Duration::from_millis(40))?;
    }
}

/// Decodes every image and resolves every local link. The demo is built apart from the pages, so
/// a link to it can stay open.
fn links(page: &mut Page<'_>, site: Site<'_>, needs_demo: bool) -> Result {
    let Site {
        base,
        root,
        demo: has_demo,
    } = site;
    let data=page.evaluate(r#"(async()=>{
        for(const image of document.images){image.loading='eager';await image.decode()}
        return {width:innerWidth,scroll:document.documentElement.scrollWidth,
          links:Array.from(document.links,a=>({href:a.href,target:!!document.getElementById(a.hash.slice(1))})),path:location.pathname}
    })()"#)?;
    ensure!(
        number(&data, "scroll")? <= number(&data, "width")?,
        "Horizontal overflow"
    );
    let mut demo = false;
    for item in list(&data, "links") {
        let href = string(item, "href")?;
        let url = Url::parse(href)?;
        if url.origin().ascii_serialization() != base {
            continue;
        }
        ensure!(
            url.path() != text(&data, "path")
                || url.fragment().is_none_or(str::is_empty)
                || item["target"] == true,
            "Missing {href}"
        );
        demo |= href == format!("{base}/demo/");
        if has_demo || !url.path().starts_with("/demo/") {
            server::local(root, url.path()).map_err(|error| format!("{href}: {error}"))?;
        }
    }
    ensure!(!needs_demo || demo, "Missing link to the demo");
    Ok(())
}

fn widths(page: &mut Page<'_>, base: &str) -> Result<BTreeSet<u32>> {
    page.call("DOM.enable", json!({}))?;
    page.call("CSS.enable", json!({}))?;
    navigate(page, &format!("{base}/showcase.html"), [1440, 920])?;
    let rules = page.call("CSS.getMediaQueries", json!({}))?;
    page.call("CSS.disable", json!({}))?;
    page.call("DOM.disable", json!({}))?;
    let mut widths = BTreeSet::from([320, 390, 768, 1440]);
    for rule in list(&rules, "medias") {
        for media in list(rule, "mediaList") {
            for e in list(media, "expressions") {
                if matches!(text(e, "feature"), "width" | "min-width" | "max-width")
                    && let Some(length) = e["computedLength"].as_f64()
                    && (319.0..1442.0).contains(&length)
                {
                    let n = length.floor() as u32;
                    widths.extend((n - 1..=n + 1).filter(|w| (320..=1440).contains(w)));
                }
            }
        }
    }
    Ok(widths)
}
fn number(v: &Value, k: &str) -> Result<f64> {
    v[k].as_f64()
        .ok_or_else(|| format!("Missing measurement {k}").into())
}

fn gallery(page: &mut Page<'_>) -> Result {
    let tabs=page.evaluate(r#"(()=>{const tabs=[...document.querySelectorAll('[data-showcase-tab]')];return {count:tabs.length,active:tabs.findIndex(t=>t.getAttribute('aria-selected')==='true'),image:!!document.querySelector('[data-showcase-img]')}})()"#)?;
    if tabs["image"] == true && tabs["count"] != 0 {
        for i in 0..tabs["count"].as_u64().ok_or("Missing tab count")? {
            let width=page.evaluate(&format!(r#"(async()=>{{document.querySelectorAll('[data-showcase-tab]')[{i}].click();const img=document.querySelector('[data-showcase-img]');img.loading='eager';await img.decode();return img.naturalWidth}})()"#))?;
            ensure!(
                width.as_u64().is_some_and(|w| w > 0),
                "Broken showcase image for tab {i}"
            );
        }
        let i = tabs["active"].as_u64().unwrap_or(0);
        page.evaluate(&format!(
            "document.querySelectorAll('[data-showcase-tab]')[{i}].click()"
        ))?;
    }
    let previews=page.evaluate(r##"Promise.all(Array.from(document.querySelectorAll("#ios-examples .native-preview"),async a=>{
      const img=a.querySelector("img");img.loading="eager";await img.decode();
      return {href:a.href,src:img.currentSrc,size:[img.naturalWidth,img.naturalHeight],expected:[Number(img.getAttribute("width")),Number(img.getAttribute("height"))]}
    }))"##)?;
    let images = previews.as_array().ok_or("Missing native previews")?;
    ensure!(!images.is_empty(), "Missing native example previews");
    for image in images {
        ensure!(
            image["src"] == image["href"] && image["size"] == image["expected"],
            "Native example does not open its full-resolution capture: {}",
            image["href"]
        );
    }
    Ok(())
}

// DOMRect and Range can only be sampled in the page's execution context.
const BOXES: &str = r#"(()=>{
  const q=s=>document.querySelector(s), rect=e=>e.getBoundingClientRect().toJSON(), box=s=>rect(q(s)), style=e=>getComputedStyle(e);
  const main=q("main"), html=document.documentElement;
  return {ref:q("[data-install-ref]")?.textContent.trim(),guide:q("[data-install-guide]")?.href,quick:q("[data-quickstart-guide]")?.href,
    content:box("main > :first-child"),header:box(".site-header"),brand:box(".brand"),actions:box(".header-actions"),
    viewport:html.clientWidth,scroll:html.scrollWidth,main:rect(main),padding:parseFloat(style(main).paddingRight),
    nav:box(".site-nav"),links:Array.from(document.querySelectorAll(".site-nav a"),rect),
    commands:Array.from(document.querySelectorAll(".card > pre.code-block:last-child"),e=>{
      const p=e.parentElement;return {box:rect(e),parent:rect(p),padding:parseFloat(style(p).paddingBottom),border:parseFloat(style(p).borderBottomWidth)}}),
    buttons:Array.from(document.querySelectorAll("main .cta-row .btn"),e=>{
      const r=document.createRange();r.selectNodeContents(e);return {box:rect(e),text:rect(r)}})}
})()"#;
/// Compares the rendered boxes, so the check follows the current gutter, font and language.
pub(super) fn boxes(v: &Value, showcase: bool, lang: &str) -> Result {
    if showcase {
        let file = if lang == "en" {
            "README.md".to_owned()
        } else {
            format!("README.{lang}.md")
        };
        let reference = string(v, "ref")?;
        ensure!(
            !reference.is_empty()
                && v["guide"] == format!("https://github.com/de-novo/dui/blob/{reference}/{file}"),
            "Release guide must match the install ref and language"
        );
        ensure!(
            v["quick"] == format!("https://github.com/de-novo/dui/blob/main/{file}#first-run"),
            "Quickstart must open the tested instructions"
        );
    }
    let n = |k: &str, p: &str| number(&v[k], p);
    let center = |k: &str| -> Result<f64> { Ok(n(k, "top")? + n(k, "height")? / 2.) };
    ensure!(
        (n("brand", "left")? - n("content", "left")?).abs() <= 1.
            && (n("actions", "right")? - n("main", "right")? + number(v, "padding")?).abs() <= 1.
            && (center("brand")? - center("actions")?).abs() <= 1.
            && n("content", "top")? > n("header", "bottom")?
            && number(v, "scroll")? <= number(v, "viewport")? + 1.,
        "Misaligned or overflowing layout"
    );
    for link in list(v, "links") {
        ensure!(
            number(link, "left")? >= n("nav", "left")? - 1.
                && number(link, "right")? <= n("nav", "right")? + 1.,
            "Navigation link requires scrolling"
        );
    }
    for c in list(v, "commands") {
        ensure!(
            (number(&c["box"], "bottom")? - number(&c["parent"], "bottom")?
                + number(c, "padding")?
                + number(c, "border")?)
            .abs()
                <= 1.,
            "Command panel above its card footer"
        );
    }
    for b in list(v, "buttons") {
        for (k, sign) in [("left", -1.), ("top", -1.), ("right", 1.), ("bottom", 1.)] {
            ensure!(
                sign * (number(&b["text"], k)? - number(&b["box"], k)?) <= 1.,
                "Clipped action"
            );
        }
    }
    Ok(())
}
fn language(page: &mut Page<'_>, lang: &Value) -> Result {
    page.evaluate(&format!(r#"(()=>{{const e=document.querySelector('[data-lang-select]');e.value={lang};e.dispatchEvent(new Event("change",{{bubbles:true}}))}})()"#))?;
    Ok(())
}
fn content(page: &mut Page<'_>, showcase: bool) -> Result {
    if showcase {
        gallery(page)?
    }
    let langs=page.evaluate("(()=>{const l=document.querySelector('[data-lang-select]');return {original:l.value,options:Array.from(l.options,o=>o.value)}})()")?;
    for lang in list(&langs, "options") {
        language(page, lang)?;
        let lang = lang.as_str().ok_or("Missing language")?;
        boxes(&page.evaluate(BOXES)?, showcase, lang)
            .map_err(|error| format!("{lang}: {error}"))?;
    }
    for _ in 0..2 {
        let theme=page.evaluate("({expected:document.documentElement.dataset.theme,scheme:getComputedStyle(document.documentElement).colorScheme})")?;
        ensure!(
            theme["scheme"] == theme["expected"].as_str().unwrap_or("dark"),
            "Native controls do not match theme"
        );
        page.evaluate("document.querySelector('[data-theme-toggle]').click()")?;
    }
    language(page, &langs["original"])
}

fn pages(site: Site<'_>) -> Result<BTreeSet<u32>> {
    let base = site.base;
    let mut page = Page::open(&[], Box::new(|_| Ok(None)))?;
    let widths = widths(&mut page, base)?;
    for file in [
        "showcase.html",
        "architecture.html",
        "cli.html",
        "examples.html",
    ] {
        for &width in &widths {
            navigate(
                &mut page,
                &format!("{base}/{file}"),
                [width, if width < 768 { 844 } else { 920 }],
            )?;
            let showcase = file == "showcase.html";
            content(&mut page, showcase).map_err(|e| format!("{file} at {width}: {e}"))?;
            if matches!(width, 390 | 1440) {
                links(&mut page, site, showcase)?;
            }
        }
    }
    Ok(widths)
}

fn until(page: &mut Page<'_>, label: &str, check: impl Fn(&Value) -> bool) -> Result<Value> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let s=page.evaluate(r#"(()=>{
          const copy=s=>{const e=document.querySelector(s);return {opacity:Number(getComputedStyle(e).opacity),rect:e.getBoundingClientRect().toJSON()}};
          const html=document.documentElement;
          return {scrollWidth:html.scrollWidth,clientWidth:html.clientWidth,width:innerWidth,height:innerHeight,smoke:html.classList.contains("has-smoke"),scroll:scrollY,
            heading:Array.from(document.querySelectorAll("h1"),e=>e.textContent).join(),claim:copy("[data-claim]"),answer:copy("[data-answer]")}
        })()"#)?;
        if check(&s) {
            return Ok(s);
        }
        ensure!(Instant::now() < deadline, "landing {label}: {s}");
        page.wait(Duration::from_millis(100))?;
    }
}
fn visible(s: &Value, k: &str) -> bool {
    s[k]["opacity"].as_f64().is_some_and(|n| n > 0.95)
}
fn inside(s: &Value, k: &str) -> bool {
    let b = &s[k]["rect"];
    ["left", "top"]
        .iter()
        .all(|side| b[*side].as_f64().is_some_and(|n| n >= 0.))
        && [("right", "width"), ("bottom", "height")]
            .iter()
            .all(|(side, limit)| {
                b[*side]
                    .as_f64()
                    .zip(s[*limit].as_f64())
                    .is_some_and(|(n, l)| n <= l)
            })
}
fn motion(page: &mut Page<'_>, value: &str) -> Result {
    page.call(
        "Emulation.setEmulatedMedia",
        json!({"features":[{"name":"prefers-reduced-motion","value":value}]}),
    )?;
    Ok(())
}
fn landing(site: Site<'_>) -> Result {
    let Site { base, root, .. } = site;
    let mut page = Page::open(
        &["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        Box::new(|_| Ok(None)),
    )?;
    let url = format!("{base}/");
    motion(&mut page, "no-preference")?;
    navigate(&mut page, &url, [1440, 920])?;
    let both = |s: &Value| visible(s, "claim") && visible(s, "answer");
    ensure!(
        until(&mut page, "without a GPU", both)?["smoke"] == false,
        "landing: smoke runs on the processor"
    );
    page.call("Page.addScriptToEvaluateOnNewDocument",json!({"source":r#"(()=>{const p=WebGL2RenderingContext.prototype,get=p.getExtension;p.getExtension=function(name){return name==="WEBGL_debug_renderer_info"?null:get.call(this,name)}})()"#}))?;
    for size in [[320, 640], [390, 844], [844, 390], [1440, 920]] {
        motion(&mut page, "no-preference")?;
        navigate(&mut page, &url, size)?;
        let start = until(&mut page, "start", |s| {
            s["smoke"] == true && visible(s, "claim") && inside(s, "claim") && !visible(s, "answer")
        })?;
        ensure!(
            number(&start, "scrollWidth")? <= number(&start, "clientWidth")?
                && start["heading"] == "AI wrote it. did u see it?",
            "Landing header or overflow at {size:?}"
        );
        page.evaluate(
            "scrollTo(0,document.querySelector('[data-stage]').offsetHeight-innerHeight)",
        )?;
        until(&mut page, "end", |s| {
            visible(s, "answer") && inside(s, "answer") && !visible(s, "claim")
        })?;
        motion(&mut page, "reduce")?;
        let still = until(&mut page, "without motion", |s| {
            s["smoke"] == false && both(s)
        })?;
        ensure!(
            number(&still, "scrollWidth")? <= number(&still, "clientWidth")?,
            "Overflow without motion {size:?}"
        );
    }
    motion(&mut page, "no-preference")?;
    navigate(&mut page, &url, [1440, 920])?;
    until(&mut page, "keyboard start", |s| {
        s["smoke"] == true && visible(s, "claim")
    })?;
    for _ in 0..6 {
        for kind in ["rawKeyDown", "keyUp"] {
            page.call(
                "Input.dispatchKeyEvent",
                json!({"type":kind,"key":"Tab","code":"Tab","windowsVirtualKeyCode":9}),
            )?;
        }
    }
    until(&mut page, "keyboard focus reveals the answer", |s| {
        visible(s, "answer")
    })?;
    page.evaluate("scrollTo(0,0)")?;
    until(&mut page, "start again", |s| visible(s, "claim"))?;
    page.evaluate("scrollTo(0,document.body.scrollHeight)")?;
    page.evaluate(
        "document.activeElement.dispatchEvent(new FocusEvent('focusin',{bubbles:true}))",
    )?;
    ensure!(
        number(&until(&mut page, "returning", |_| true)?, "scroll")? > 0.,
        "Focus reset scroll"
    );
    page.call("Emulation.setEmulatedMedia", json!({"features":[]}))?;
    links(&mut page, site, true)?;
    let meta=page.evaluate(r#"({canonical:document.querySelector("link[rel=canonical]")?.href,description:document.querySelector("meta[name=description]")?.content,image:document.querySelector("meta[property='og:image']")?.content,type:JSON.parse(document.querySelector("script[type='application/ld+json']").text)["@type"]})"#)?;
    ensure!(
        meta["canonical"] == "https://dui.sh/"
            && meta["type"] == "SoftwareApplication"
            && !text(&meta, "description").is_empty(),
        "Invalid landing metadata {meta}"
    );
    let image = Url::parse(string(&meta, "image")?)?;
    for name in [image.path(), "sitemap.xml", "robots.txt"] {
        server::local(root, name).map_err(|error| format!("landing: missing {name}: {error}"))?;
    }
    Ok(())
}

/// Checks every page. Returns the widths at which the layout was checked.
pub(super) fn check(site: Site<'_>) -> Result<BTreeSet<u32>> {
    // Software rendering makes the landing page slow, so both run at once.
    let (content, landing) = std::thread::scope(|scope| {
        let landing = scope.spawn(|| landing(site).map_err(|error| error.to_string()));
        (pages(site), landing.join())
    });
    landing.map_err(|_| "The landing page check panicked")??;
    content
}
