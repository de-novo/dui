//! Compare the worker's complete sampler input, including the compiled rule.
use super::*;

#[test]
fn property_lists_share_the_same_offsets_and_cycle_easings() {
    let out = run_timer_fixture(
        r#"document.body.animate({
            opacity:[0, 0.5, 1], left:['0px','10px'], easing:['ease-in','ease-out'],
            offset:[0,0.2], composite:['add','auto']
        },{duration:200, iterations:Infinity, direction:'alternate-reverse',easing:'ease'});"#,
    );
    let effect = &out["scriptEffects"][0];
    assert_eq!(
        effect["rule"],
        concat!(
            "@keyframes dui-script-0{",
            "0%{opacity:0;left:0px;animation-timing-function:ease-in;animation-composition:add}",
            "20%{opacity:0.5;animation-timing-function:ease-out}",
            "100%{opacity:1;left:10px;animation-timing-function:ease-in;animation-composition:add}}"
        )
    );
    assert_eq!(effect["timing"]["direction"], "alternateReverse");
    assert_eq!(effect["timing"]["durationMs"], 200);
    assert_eq!(effect["timing"]["iterations"], "infinite");
    assert_eq!(effect["timing"]["fill"], "none");
    assert_eq!(effect["composition"], "replace");
    assert_eq!(effect["easing"], "ease");
}

#[test]
fn repeated_offsets_keep_both_sides_of_the_jump_and_skip_non_idl_names() {
    let out = run_timer_fixture(
        r#"document.body.animate([
            {backgroundColor:'#f00', '--gap':'2px', get 'not-idl'(){throw Error('skipped');}},
            {offset:0.5, transform:'none',easing:'steps(2)',composite:'add'},
            {offset:0.5, transform:'scale(2)'},
            {opacity:'1}',width:'url(a;b)'}
        ],100);"#,
    );
    assert_eq!(
        out["scriptEffects"][0]["rule"],
        concat!(
            "@keyframes dui-script-0{",
            "0%{background-color:#f00;--gap:2px;animation-timing-function:linear}",
            "49.9999999%{transform:none;animation-timing-function:steps(2);animation-composition:add}",
            "50%{transform:scale(2);animation-timing-function:linear}",
            "100%{width:url(a;b);animation-timing-function:linear}}"
        )
    );
}

#[test]
fn rejected_keyframes_do_not_consume_the_update_budget() {
    let out = run_timer_fixture(
        r#"
        const start = (frames, options = 10) => {
          try {document.body.animate(frames, options);return 'ok'}
          catch (error) {return error.name}
        };
        const errors = [[.6,.5],[-1],[2],[NaN]].map(list => start(list.map(offset=>({offset}))));
        errors.push(start([{composite:'other'}]),start([], {direction:'sideways'}));
        document.body.dataset.errors = errors.join(',');
        for (let index=0;index<512;index++) start(null, {duration:1, iterations:Infinity});
        document.body.dataset.limit = start([]);
        "#,
    );
    let html = out["html"].as_str().expect("html");
    assert!(
        html.contains("TypeError,TypeError,TypeError,TypeError,TypeError,TypeError"),
        "{html}"
    );
    assert!(html.contains("data-limit=\"NotSupportedError\""), "{html}");
    assert_eq!(out["scriptAnimationCount"], 512);
    assert_eq!(out["scriptEffects"], serde_json::json!([]));
}

#[test]
fn finish_and_cancel_notify_after_promise_reactions_in_call_order() {
    let out = run_timer_fixture(&order_recorder(
        r#"
        const active = document.body.animate([{cssFloat:'left',cssOffset:'none'}],{duration:100,fill:'forwards'});
        active.finished.then(() => mark('resolved'));
        active.onfinish = () => mark('finished');
        active.oncancel = () => mark('cancelled');
        active.finish();
        active.finish();
        mark(active.currentTime);
        active.cancel();
        active.cancel();
        mark(String(active.currentTime));
        mark(document.getAnimations().length);
        "#,
    ));
    assert_eq!(
        order_attribute(&out),
        "100;null;0;resolved;finished;cancelled;"
    );
    assert_eq!(out["scriptEffects"], serde_json::json!([]));
}

#[test]
fn keyframe_values_can_start_another_effect_during_conversion() {
    let out = run_timer_fixture(
        r#"const element = document.body;
        const nested = {toString() {
            element.animate({width:['3px','4px']}, 40);
            return 'hotpink';
        }};
        element.animate([{cssFloat:'left',cssOffset:'none',color:nested}], 100);"#,
    );
    let rules = out["scriptEffects"].as_array().expect("effects");
    assert_eq!(rules.len(), 2);
    assert!(
        rules[0]["rule"]
            .as_str()
            .expect("nested")
            .contains("100%{width:4px;")
    );
    assert!(
        rules[1]["rule"]
            .as_str()
            .expect("outer")
            .contains("100%{float:left;offset:none;color:hotpink;")
    );
}

#[test]
fn property_values_are_read_in_declaration_order_before_offsets_are_merged() {
    let out = run_timer_fixture(&order_recorder(
        r#"
        function values(name, count) {
            const list = [];
            for (let i=0;i<count;i++) Object.defineProperty(list,i,{
                get(){ mark(name+i); return i; }
            });
            return list;
        }
        document.body.animate({
            opacity:values('a',3), zIndex:values('b',2),
            easing:['ease', 'linear'], composite:['add','auto']
        },100);
        "#,
    ));
    assert_eq!(order_attribute(&out), "a0;a1;a2;b0;b1;");
    let rule = out["scriptEffects"][0]["rule"].as_str().expect("rule");
    assert!(
        rule.contains(
            "100%{opacity:2;z-index:1;animation-timing-function:ease;animation-composition:add}"
        ),
        "{rule}"
    );
}

#[test]
fn missing_and_explicit_offsets_keep_the_original_distances() {
    let out = run_timer_fixture(
        r#"for (const frames of [
            [{},{},{},{}], [{opacity:0}], [{},{offset:0.8},{}],
            {opacity:[0,.5,1],left:['0px','10px'],easing:['ease-in','ease-out']},
            {opacity:[0,1,0],offset:[0,.2]}
        ]) document.body.animate(frames, 100);"#,
    );
    let effects = out["scriptEffects"].as_array().expect("recorded effects");
    let expected = [
        ["0", "33.333333333", "66.666666667", "100"].as_slice(),
        &["100"],
        &["0", "80", "100"],
        &["0", "50", "100"],
        &["0", "20", "100"],
    ];
    assert_eq!(effects.len(), expected.len());
    for (effect, expected) in effects.iter().zip(expected) {
        let css = effect["rule"].as_str().expect("compiled keyframes");
        let positions: Vec<_> = css
            .split_once('{')
            .expect("opening brace")
            .1
            .split('}')
            .filter_map(|block| block.split_once("%{").map(|(offset, _)| offset))
            .collect();
        assert_eq!(positions, expected, "{css}");
    }
    assert_eq!(
        effects[3]["rule"],
        concat!(
            "@keyframes dui-script-3{",
            "0%{opacity:0;left:0px;animation-timing-function:ease-in}",
            "50%{opacity:0.5;animation-timing-function:ease-out}",
            "100%{opacity:1;left:10px;animation-timing-function:ease-in}}"
        )
    );
}

#[test]
fn animation_listeners_can_replace_the_live_callback_before_dispatch() {
    let output = run_timer_fixture(&order_recorder(
        r#"
const animation = document.body.animate([], 2);
animation.addEventListener('finish', () => {
  mark('listener');
  let reads = 0;
  Object.defineProperty(animation, 'onfinish', {get() {
    const count = ++reads;
    mark('read' + count);
    const callback = function(event) {
      mark([count, this === animation, event.target === animation].join(':'));
    };
    callback.call = () => mark('unexpected');
    return callback;
  }});
});"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "listener;read1;read2;2:true:true;",
        "{output}"
    );
}
