//! Suspends an operation while the host answers. The host polls it, so there
//! is no waker and no other task.
use std::{
    cell::RefCell,
    future::{Future, poll_fn},
    pin::Pin,
    task::{Context, Poll, Waker},
};

/// What the host does next, and the bytes for it.
pub type Reply = (u32, Vec<u8>);
type Operation = Pin<Box<dyn Future<Output = Reply>>>;

thread_local! {
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static REQUEST: RefCell<Option<Reply>> = const { RefCell::new(None) };
    static OPERATION: RefCell<Option<Operation>> = const { RefCell::new(None) };
}

pub fn buffer(length: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|bytes| {
        bytes.clear();
        if bytes.try_reserve_exact(length).is_err() {
            return std::ptr::null_mut();
        }
        bytes.resize(length, 0);
        bytes.as_mut_ptr()
    })
}

pub fn address() -> *const u8 {
    BUFFER.with_borrow(Vec::as_ptr)
}

pub fn length() -> usize {
    BUFFER.with_borrow(Vec::len)
}

pub fn take() -> Vec<u8> {
    BUFFER.take()
}

/// Leaves the bytes for the host, which reads them from the start of the buffer.
pub fn finish((code, bytes): Reply) -> u32 {
    BUFFER.replace(bytes);
    code
}

/// Pauses the running operation until the host has answered.
pub async fn ask(code: u32, bytes: Vec<u8>) -> Vec<u8> {
    let mut request = Some((code, bytes));
    poll_fn(|_| match request.take() {
        Some(request) => {
            REQUEST.set(Some(request));
            Poll::Pending
        }
        None => Poll::Ready(take()),
    })
    .await
}

pub fn start(operation: impl Future<Output = Reply> + 'static) -> u32 {
    advance(Box::pin(operation))
}

pub fn resume() -> u32 {
    let operation = OPERATION.take().expect("a paused operation");
    advance(operation)
}

fn advance(mut operation: Operation) -> u32 {
    match operation
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(reply) => finish(reply),
        Poll::Pending => {
            OPERATION.set(Some(operation));
            finish(REQUEST.take().expect("the request of a paused operation"))
        }
    }
}
