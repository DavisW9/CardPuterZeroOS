//! SDK v1 for C, C++ and Python: `libgh0st_app`, the C ABI over the
//! `gh0st-app` crate. `include/gh0st_app.h` is the contract, written by
//! hand; `include/gh0st_app.hpp` and `python/gh0st_app` sit on it.
//! `docs/sdk-c.md` and `docs/sdk-python.md` are the guides.
//!
//! No panic crosses into C: an exported call checks what it is given and
//! does nothing on a NULL. The release profile aborts on a panic, so a bug
//! in here ends the process rather than unwind into the app.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod abi;
mod bars;
mod cx;
mod page;
mod run;
mod ui;
mod widgets;

#[cfg(test)]
mod layout;
