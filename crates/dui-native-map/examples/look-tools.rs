//! Measured look builders. Only the developer tools load this synchronous Wasm module.
#![cfg(any(test, target_arch = "wasm32"))]
#![expect(
    dead_code,
    reason = "apple-looks uses all of these modules; the comparison of pictures only needs UIKit"
)]

#[path = "look/builders/mod.rs"]
mod builders;
#[cfg(target_arch = "wasm32")]
#[path = "look/host.rs"]
mod host;
#[path = "look/inactive.rs"]
mod inactive;
#[path = "look/limits.rs"]
mod limits;
#[path = "look/marks.rs"]
mod marks;
#[path = "look/measure.rs"]
mod measure;
#[path = "look/native/mod.rs"]
mod native;
#[path = "look/paint.rs"]
mod paint;
#[path = "look/selection.rs"]
mod selection;
#[path = "look/tint.rs"]
mod tint;
#[path = "look/uikit/mod.rs"]
mod uikit;

use measure::{Color, channels, hex, near, nearest, over, round};
