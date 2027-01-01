//! A page chooses its next action from a named mark or a frame event.
use super::{evaluate, json};

#[test]
fn marks_and_measures_resolve_the_most_recent_surviving_entry() {
    let observed = evaluate(
        r#"
        const p = performance, detail = { result: 'retry' };
        const first = p.mark('arrived', {startTime:1});
        const second = p.mark('arrived', {startTime:2.25,detail});
        p.mark('keep', {startTime:Infinity});
        const measure = p.measure('arrived', {start:'arrived', end:5, duration:50, detail});
        const all = p.getEntriesByName('arrived');
        all.pop();
        const subset = p.getEntriesByName('arrived','mark');
        p.clearMarks('arrived');
        const fallback = p.measure('fallback','arrived','responseStart');
        const order = p.getEntries().map(x=>x.entryType);
        p.clearMeasures('arrived');
        const retained = p.getEntries().slice(1).map(x=>x.name);
        p.clearMarks();
        p.clearMeasures();
        p.clearResourceTimings();
        p.setResourceTimingBufferSize(0);
        return [
          subset[0] === first, subset[1] === second, measure.detail === detail,
          second.toJSON().detail === detail, typeof second.toJSON().toJSON,
          measure.startTime,measure.duration, fallback.startTime, fallback.duration,
          order, retained, p.getEntries().map(x=>x.entryType)
        ];"#,
    );
    assert_eq!(
        observed,
        json!([
            true,
            true,
            true,
            true,
            "undefined",
            2.25,
            2.75,
            0,
            0,
            ["navigation", "mark", "measure", "measure"],
            ["keep", "fallback"],
            ["navigation"]
        ])
    );
}

#[test]
fn the_timeline_controls_a_visible_choice_after_a_delayed_result() {
    let observed = evaluate(
        r#"
        const p = performance;
        p.mark('requested');
        await new Promise(resolve=>setTimeout(resolve,25));
        const end = p.mark('answered', {startTime:NaN});
        const span = p.measure('wait', 'requested','answered');
        const result = document.body.appendChild(document.createElement('button'));
        result.textContent = span.duration >= 25 ? 'Retry' : 'Open';
        const pairs = [
            p.measure('a',{start:7,duration:4}),
            p.measure('b',{end:8,duration:12}),
            p.measure('c',{duration:21}),
            p.measure('d',{start:7,duration:Infinity}),
            p.measure('e',7,-5), p.measure('f',Infinity,'missing'),
            p.measure('g','responseEnd','answered'),
            p.measure('h',{start:'requested',end:'answered',duration:40})
        ];
        return [result.textContent,end.startTime,span.duration,pairs.map(x=>[x.startTime,x.duration])];"#,
    );
    assert_eq!(
        observed,
        json!([
            "Retry",
            25,
            25,
            [
                [7, 4],
                [-4, 12],
                [0, 25],
                [7, 18],
                [7, -12],
                [0, 25],
                [0, 25],
                [0, 25]
            ]
        ])
    );
}

#[test]
fn navigation_values_are_live_but_marks_take_precedence() {
    let observed = evaluate(
        r#"
        const p = performance;
        const [nav] = p.getEntriesByType('navigation');
        const original = nav.toJSON();
        nav.responseStart = 8;
        const changed = p.measure('from-nav','responseStart',11);
        const mark = p.mark('responseStart',{startTime:9});
        const marked = p.measure('from-mark','responseStart',11);
        mark.name='old';
        const renamed = p.measure('renamed','responseStart',11);
        return [nav === p.getEntries()[0],original.name === location.href,original.entryType,original.type,
          original.initiatorType,original.nextHopProtocol,original.responseStart,original.redirectCount,
          changed.duration,marked.duration,renamed.duration,p.getEntriesByName('old')[0]===mark,
          Object.keys(original).length,p.toJSON().timeOrigin === p.timeOrigin];
        "#,
    );
    assert_eq!(
        observed,
        json!([
            true,
            true,
            "navigation",
            "navigate",
            "navigation",
            "",
            0,
            0,
            3,
            2,
            3,
            true,
            31,
            true
        ])
    );
}

#[test]
fn delivery_does_not_replace_a_nested_frames_creation_time() {
    let observed = evaluate(
        r#"
        const pause = ms => new Promise(resolve=>setTimeout(resolve,ms));
        const child = view => view.document.body.appendChild(view.document.createElement('iframe')).contentWindow;
        await pause(15);
        const outer = child(window);
        await pause(5);
        const inner = child(outer);
        await pause(7);
        const message = new inner.Event('ready');
        const origin = message.timeStamp;
        await pause(13);
        inner.document.addEventListener('ready', event => {
            inner.document.body.textContent = event.timeStamp === origin ? 'Open' : 'Retry';
        });
        inner.document.dispatchEvent(message);
        return [origin, message.timeStamp, performance.now(), outer.performance.now(),
          inner.performance.now(), inner.document.body.textContent];"#,
    );
    assert_eq!(observed, json!([7, 7, 40, 25, 20, "Open"]));
}

#[test]
fn getter_order_keeps_the_original_choice_of_bounds() {
    let observed = evaluate(
        r#"
        const reads = [];
        const p = performance;
        const initial = p.mark('first', {startTime:12});
        const newer = {get start(){
            reads.push('start');
            return 'first';
        },get end(){
            reads.push('end');
            return undefined;
        },get duration(){
            reads.push('duration');
            return 3;
        },get detail(){
            reads.push('detail');
            return initial;
        }};
        const request = {
            toString() {
                p.measure('nested', 1, 9);
                return 'span';
            }
        };
        const entry = p.measure(request,newer);
        return [reads,entry.detail === initial,entry.startTime,entry.duration,
          p.getEntriesByType('measure').map(x=>[x.name,x.startTime,x.duration])];"#,
    );
    assert_eq!(
        observed,
        json!([
            [
                "detail", "start", "end", "duration", "duration", "start", "duration"
            ],
            true,
            12,
            3,
            [["nested", 1, 8], ["span", 12, 3]]
        ])
    );
}

#[test]
fn a_name_conversion_can_reenter_an_entry_query_without_changing_its_cursor() {
    let actual = evaluate(
        r#"
        const p = performance;
        const first = p.mark('a', {startTime: 1});
        const second = p.mark('b', {startTime: 2});
        const reads = [];
        const name = { toString(){
            reads.push('name');
            return 'a';
        } };
        const type = { toString(){
            reads.push('type');
            p.mark('a', {startTime: 9});
            reads.push(p.getEntriesByName('a').length);
            return 'mark';
        } };
        const found = p.getEntriesByName(name, type);
        const latest = p.measure('span', 'a', 12);
        const deleted = { toString(){
            reads.push('clear');
            return 'a';
        } };
        p.clearMarks(deleted);
        const rest = p.getEntriesByType('mark');
        return [reads, found.length, found[0] === first, latest.duration,
            rest.length, rest[0] === second, p.getEntriesByName('span')[0] === latest];"#,
    );
    assert_eq!(
        actual,
        json!([
            ["name", "name", "type", 2, "name", "clear", "clear", "clear"],
            1,
            true,
            3,
            1,
            true,
            true
        ])
    );
}

#[test]
fn changed_mark_values_and_duration_getters_keep_their_realm_coercions() {
    let result = evaluate(
        r#"
        const p = performance, trace = [];
        const held = { valueOf() { trace.push("start"); return 4; } };
        p.mark('ready').startTime = held;
        const entry = p.measure({
            toString() {
                trace.push("name");
                p.measure('nested', {start: 200, end: 210});
                return "outer";
            }
        }, 'ready', 11);
        let reads = 0;
        const other = p.measure('switch', {
            start: 2,
            get duration() {
                trace.push("duration");
                return ++reads === 3 ? "3" : 5;
            }
        });
        return [trace, entry.startTime === held, entry.duration, other.startTime, other.duration,
                p.getEntriesByType('measure').map(m => m.name)];
        "#,
    );
    assert_eq!(
        result,
        json!([
            ["name", "start", "duration", "duration", "duration"],
            true,
            7,
            2,
            21,
            ["nested", "outer", "switch"]
        ])
    );
}

/// `Performance` is an event target: <https://www.w3.org/TR/hr-time-3/#sec-performance>. The
/// toolbar of Astro 7.5 listens for a full resource buffer before anything else runs.
#[test]
fn the_clock_of_a_page_takes_event_listeners() {
    let observed = evaluate(
        r#"
        const p = performance, heard = [];
        const listen = event => heard.push([
          event.type, event.detail, event.target === p, event.currentTarget === p
        ]);
        p.addEventListener('resourcetimingbufferfull', listen);
        p.addEventListener('stop', event => event.preventDefault());
        p.dispatchEvent(new CustomEvent('resourcetimingbufferfull', {detail:1}));
        p.removeEventListener('resourcetimingbufferfull', listen);
        p.dispatchEvent(new CustomEvent('resourcetimingbufferfull', {detail:2}));
        const passed = p.dispatchEvent(new Event('stop', {cancelable:true}));
        return [
          heard, passed, p === window.performance, p instanceof EventTarget,
          Object.prototype.toString.call(p), p.now(), p.getEntries().length
        ];"#,
    );
    assert_eq!(
        observed,
        json!([
            [["resourcetimingbufferfull", 1, true, true]],
            false,
            true,
            true,
            "[object Performance]",
            0,
            1
        ])
    );
}
