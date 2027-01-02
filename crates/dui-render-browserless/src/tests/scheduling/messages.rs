//! Posted messages must use the same bounded event loop as timer-driven visits.
use super::*;

fn observe(script: &str, want: &str) {
    let output = run_timer_fixture(&order_recorder(script));
    assert_eq!(order_attribute(&output), want, "{output}");
}

#[test]
fn a_paused_receiver_keeps_accepted_packets_after_the_sender_closes() {
    observe(
        r#"const {port1: tx, port2: rx} = new MessageChannel();
const data = { label: 'first' };
tx.postMessage(data);
data.label = 'second';
tx.postMessage(data);
tx.close();
tx.postMessage(() => 1);
rx.postMessage(() => 2);
setTimeout(() => mark('timer'), 0);
rx.onmessage = () => mark('replaced');
rx.onmessage = e => mark(e.data.label);
rx.start();
Promise.resolve().then(() => mark('promise'));"#,
        "promise;timer;first;second;",
    );
}

#[test]
fn starting_during_clone_releases_older_packets_first() {
    observe(
        r#"const {port1: tx, port2: rx} = new MessageChannel();
rx.addEventListener('message', e => mark(e.data.label));
tx.postMessage({label: 'queued'});
tx.postMessage({get label() {
  rx.start();
  tx.postMessage({label: 'nested'});
  return 'outer';
}});
rx.start();
mark('sent');"#,
        "sent;queued;nested;outer;",
    );
}

#[test]
fn closing_during_clone_or_before_start_discards_the_receivers_work() {
    observe(
        r#"for (const running of [false, true]) {
  const {port1: tx, port2: rx} = new MessageChannel();
  rx.addEventListener('message', () => mark('unexpected'));
  if (running) rx.start();
  tx.postMessage('waiting');
  tx.postMessage({get value() {
    rx.close();
    return 'drop';
  }});
  rx.close();
  rx.start();
  tx.postMessage(() => 3);
  mark('closed');
}
setTimeout(() => mark('done'), 0);"#,
        "closed;closed;done;",
    );
}

#[test]
fn only_an_accepted_origin_can_detach_the_payload() {
    observe(
        r#"const data = new ArrayBuffer(12);
window.addEventListener('message', e => mark(e.data.byteLength || e.data));
window.postMessage(data, 'https://unrelated.invalid', [data]);
mark(data.byteLength);
for (const value of ['invalid origin', 'data:text/plain,test']) {
  try { window.postMessage('no', value); } catch (error) { mark(error.name); }
}
window.postMessage('default');
window.postMessage('root', '/');
window.postMessage('any', '*');
window.postMessage(data, {targetOrigin: location.origin + '/path', transfer: [data]});
mark(data.byteLength);"#,
        "12;SyntaxError;SyntaxError;0;default;root;any;12;",
    );
}

#[test]
fn an_inherited_frame_origin_uses_the_surrounding_document_for_delivery() {
    observe(
        r#"const frame = document.createElement('iframe');
document.body.appendChild(frame);
const child = frame.contentWindow;
child.addEventListener('message', e => mark(e.data + ':' + (e.source === window)));
child.postMessage('inherited');
child.postMessage('same', location.origin);
child.postMessage('ignore', 'https://unrelated.invalid');
child.postMessage('star', '*');
mark('sent');"#,
        "sent;inherited:true;same:true;star:true;",
    );
}

#[test]
fn frame_messages_share_timer_and_microtask_checkpoints() {
    observe(
        r#"const f=document.body.appendChild(document.createElement('iframe')), child=f.contentWindow;
child.addEventListener('message', e=>{
 mark(e.data.value + ':' + (e.source===window) + ':' + (e.origin===location.origin));
 child.Promise.resolve().then(()=>mark('child-micro'));
});
setTimeout(()=>{mark('timer');Promise.resolve().then(()=>mark('timer-micro'))},0);
const data={value:'first'};
child.postMessage(data, '/');
data.value='second';
child.postMessage(data, {targetOrigin:location.origin});
child.postMessage('drop', 'https://unrelated.invalid');
Promise.resolve().then(()=>mark('micro'));
mark('sync');"#,
        "sync;micro;timer;timer-micro;first:true:true;child-micro;second:true:true;child-micro;",
    );
}

#[test]
fn a_reinserted_frame_does_not_receive_the_old_windows_message() {
    observe(
        r#"const frame = document.body.appendChild(document.createElement('iframe'));
const old = frame.contentWindow;
old.addEventListener('message', () => mark('stale'));
old.postMessage(1, '*');
frame.remove();
document.body.append(frame);
mark(old !== frame.contentWindow);
setTimeout(() => mark('end'), 2);"#,
        "true;end;",
    );
}

#[test]
fn closing_the_sender_during_clone_keeps_distinct_receivers_and_their_own_copies() {
    observe(
        r#"const tx = new BroadcastChannel('room');
const first = new BroadcastChannel('room');
const closed = new BroadcastChannel('room');
const second = new BroadcastChannel('room');
tx.onmessage = () => mark('self');
first.onmessage = e => { mark('first:' + e.data.value); e.data.value = 99; };
second.onmessage = e => mark('second:' + e.data.value);
closed.onmessage = () => mark('unexpected');
tx.postMessage({get value(){
    tx.close();
    const created = new BroadcastChannel('room');
    created.onmessage = e => mark('new:' + e.data.value);
    return 7;
}});
closed.close();
try { tx.postMessage('late'); } catch (e) { mark(e.name); }
mark('sent');"#,
        "InvalidStateError;sent;first:7;second:7;new:7;",
    );
}

#[test]
fn a_dropped_window_message_reads_options_in_order_without_consuming_transfers() {
    observe(
        r#"const target = 'https://unrelated.invalid';
const list = {get [Symbol.iterator]() { mark('consumed'); throw Error('late'); }};
postMessage(null, {get targetOrigin() { mark('origin'); return target; },
                   get transfer() { mark('transfer'); return list; }});
const origin = ['*'];
Object.defineProperty(origin, 'targetOrigin', {get(){mark('wrong overload');}});
window.onmessage = e => mark(e.data);
postMessage('arrived', origin);
mark('sent');"#,
        "origin;transfer;sent;arrived;",
    );
}
