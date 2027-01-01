//! Finds an installed Chromium, starts it and speaks its DevTools protocol over a pipe.
//!
//! dui's opt-in captures and the development checks share it. Nothing here decides to start a
//! browser: the default path never calls this crate.

#![deny(clippy::wildcard_enum_match_arm)]

mod cdp;
mod chrome;
mod install;
mod process;

pub use cdp::{CDP_TIMEOUT, CdpWriter, cdp_read_timeout, is_cdp_timeout_for, read_cdp_message};
pub use chrome::Chrome;
pub use install::{candidates, executable, installed, missing_detail, version_tag};
pub use process::BrowserProcess;
