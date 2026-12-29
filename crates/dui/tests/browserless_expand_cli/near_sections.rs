//! Sections with `content-visibility: auto` (#2762). Chrome skips their contents until the
//! first frame, then lays out those that start near the viewport, and calls the observers
//! after that. A read in the task that adds such a section finds the placeholder.
//!
//! Every height and place is what Chrome 159.0.8154.112 gives the first call of an
//! `IntersectionObserver` at 390x844 and 1440x920.

use crate::expanded::report_json;
use crate::fixture::{run_expand, write_fixture};
use serde_json::Value;

const SIZES: [(f64, f64); 2] = [(390.0, 844.0), (1440.0, 920.0)];

/// Runs a page whose `script` finds the empty `main` as `host` and the viewport height as `H`.
/// `watch(element, name)` notes the first call of an observer in `data-NAME` as `TOP,HEIGHT`.
fn run((width, height): (f64, f64), script: &str) -> (String, Value) {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        &format!(
            r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
const H=innerHeight;
const sheet=document.createElement('style');
sheet.textContent='.auto{{content-visibility:auto}}.given{{contain-intrinsic-size:auto 200px}}';
document.head.append(sheet);
const note=(name,value)=>host.setAttribute(`data-${{name}}`,value);
const watch=(element,name,then)=>{{
  const observer=new IntersectionObserver(entries=>{{
    const box=entries[0].boundingClientRect;
    observer.disconnect();
    note(name,`${{Math.round(box.top)}},${{Math.round(box.height)}}`);
    if(then) then();
  }});
  observer.observe(element);
}};
const block=height=>`<div style="height:${{height}}px"></div>`;
{script}
"#
        ),
    );
    let path = root.join("report.json");
    let (response, stderr) = run_expand(
        root,
        &root.join("expanded.json"),
        &[
            "--execute",
            "--execution-report",
            path.to_str().expect("path"),
            "--width",
            &width.to_string(),
            "--height",
            &height.to_string(),
        ],
    );
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let html = report["html"].as_str().expect("document").to_owned();
    (html, report)
}

fn at_both_sizes(check: impl Fn((f64, f64)) + Sync) {
    std::thread::scope(|scope| {
        for size in SIZES {
            let check = &check;
            scope.spawn(move || check(size));
        }
    });
}

#[track_caller]
fn has(html: &str, name: &str, value: &str) {
    let mark = format!("data-{name}=\"{value}\"");
    assert!(html.contains(&mark), "{mark}: {html}");
}

#[track_caller]
fn never(html: &str, name: &str) {
    assert!(!html.contains(&format!("data-{name}=")), "{name}: {html}");
}

/// The page is the same document for all four reads, so an answer that is kept for the
/// observer must not reach the others.
#[test]
fn only_the_observer_of_a_near_section_gets_its_laid_out_box() {
    at_both_sizes(|size| {
        let (html, _) = run(
            size,
            r#"
const start=Math.round(H*2.4);
host.innerHTML=block(start)+'<section class="auto given">'+block(700)+'</section><p style="margin:0;height:10px"></p>';
const section=host.querySelector('section'),after=host.querySelector('p');
const height=()=>String(section.getBoundingClientRect().height);
note('early',height());
new ResizeObserver(()=>note('resized','called')).observe(section);
watch(section,'first',()=>{
  note('later',height());
  section.firstChild.style.height='300px';
  note('changed',height());
  section.firstChild.style.height='700px';
});
watch(after,'after');
"#,
        );
        let start = (size.1 * 2.4).round();
        has(&html, "first", &format!("{start},700"));
        has(&html, "after", &format!("{},10", start + 700.0));
        // Chrome answers 200, and 700 after the first frame. Which of the two is not known.
        has(&html, "early", "NaN");
        has(&html, "later", "NaN");
        has(&html, "changed", "NaN");
        never(&html, "resized");
    });
}

#[test]
fn a_section_too_far_down_stays_unknown_and_says_so() {
    at_both_sizes(|size| {
        let (html, report) = run(
            size,
            r#"
host.innerHTML=block(H*3)+'<section class="auto given">'+block(700)+'</section>';
watch(host.firstChild,'before');
watch(host.querySelector('section'),'first');
"#,
        );
        has(&html, "before", &format!("0,{}", size.1 * 3.0));
        never(&html, "first");
        let rounds = report["layoutBridge"].to_string();
        let reason = "content-visibility: auto may start 3.00 viewport heights down";
        assert!(rounds.contains(reason), "{rounds}");
    });
}

/// A placeholder that is taller than the contents moves the sections after it further down
/// while the browser decides.
#[test]
fn the_placeholders_before_a_section_count_for_its_distance() {
    at_both_sizes(|size| {
        let (html, _) = run(
            size,
            r#"
host.innerHTML=block(H)+('<section class="auto given">'+block(100)+'</section>').repeat(8);
[...host.querySelectorAll('section')].forEach((section,index)=>watch(section,`s${index}`));
"#,
        );
        for index in 0..7 {
            let top = size.1 + 100.0 * f64::from(index);
            has(&html, &format!("s{index}"), &format!("{top},100"));
        }
        // Chrome gives 200 for the last one, whose placeholder starts 2.5 screens down or more.
        never(&html, "s7");
    });
}

#[test]
fn a_section_whose_place_is_not_proven_stays_unknown() {
    at_both_sizes(|size| {
        // The inner section of the first one is skipped with it, and laid out a frame later.
        let (html, _) = run(
            size,
            r#"
const section=content=>'<section class="auto given">'+content+'</section>';
host.innerHTML=section(section(block(300)))+section(block(700))+
  '<div style="height:1px;overflow:hidden">'+section(block(700))+'</div>'+
  '<div style="width:300px;margin-left:9000px">'+section(block(700))+'</div>';
[...host.querySelectorAll('section')].forEach((element,index)=>watch(element,`s${index}`));
"#,
        );
        for index in 0..5 {
            never(&html, &format!("s{index}"));
        }
    });
}

#[test]
fn hidden_contents_keep_their_placeholder_for_every_read() {
    at_both_sizes(|size| {
        let (html, _) = run(
            size,
            r#"
host.innerHTML='<section class="given" style="content-visibility:hidden">'+block(700)+'</section>';
const section=host.firstChild;
note('early',String(section.getBoundingClientRect().height));
watch(section,'first');
"#,
        );
        has(&html, "early", "200");
        has(&html, "first", "0,200");
    });
}

/// Chrome lays out what is near the place that the page was scrolled to before its first frame.
#[test]
fn a_page_that_scrolls_itself_leaves_its_sections_unknown() {
    at_both_sizes(|size| {
        let (html, _) = run(
            size,
            r#"
host.innerHTML='<section class="auto given">'+block(700)+'</section>'+block(9000);
scrollTo(0,8000);
watch(host.firstChild,'first');
"#,
        );
        never(&html, "first");
    });
}
