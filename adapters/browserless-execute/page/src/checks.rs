//! Ways to fail on purpose. A page of the checks calls them.
use crate::{Output, call, host, interface::method};
use js_sys::Promise;
use std::{cell::RefCell, hint::black_box};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = queueMicrotask)]
    fn queue_microtask(task: &JsValue);
}

/// A name and what a page call of that name does.
type Failure = (&'static str, fn(&JsValue) -> Output);

thread_local!(static HELD: RefCell<Vec<JsValue>> = const { RefCell::new(Vec::new()) });

fn deeper(depth: u64) -> u64 {
    let filled = black_box([depth; 64]);
    if depth == 0 {
        0
    } else {
        deeper(black_box(depth - 1)) + filled[7]
    }
}

fn abort() {
    std::process::abort()
}

pub fn install() -> Output<()> {
    let failures: [Failure; 9] = [
        ("panics", |_| panic!("a rule of ours failed")),
        ("borrowsTwice", |page| {
            let cell = RefCell::new(0);
            let _first = cell.borrow_mut();
            call(page, "call", &[])?;
            *cell.borrow_mut() += 1;
            Ok(JsValue::UNDEFINED)
        }),
        ("traps", |_| std::process::abort()),
        ("overflows", |_| Ok((deeper(1 << 40) as f64).into())),
        ("exhausts", |_| {
            let mut all = Vec::new();
            loop {
                all.push(black_box(vec![1_u8; 1 << 28]));
            }
        }),
        // The engine calls these itself, so no call of the page is around them.
        ("trapsLater", |_| {
            queue_microtask(&Closure::once_into_js(abort));
            Ok(JsValue::UNDEFINED)
        }),
        ("trapsInPromise", |_| {
            let trap = Closure::once_into_js(|_: JsValue| abort());
            call(&Promise::resolve(&JsValue::NULL), "then", &[trap])
        }),
        // The stack grows down to address zero, so the address of a value on it is what is left.
        ("stackLeft", |page| {
            let local = black_box(page.is_null());
            Ok((black_box(&raw const local) as usize as f64).into())
        }),
        // The counter-test of the collection check: a value of the page held here is never freed.
        ("holds", |page| {
            HELD.with_borrow_mut(|held| held.push(page.clone()));
            Ok(JsValue::UNDEFINED)
        }),
    ];
    for (name, run) in failures {
        host::define(
            name,
            method(name, 0, move |page| run(&page.arg(0)))?.as_ref(),
        )?;
    }
    Ok(())
}
