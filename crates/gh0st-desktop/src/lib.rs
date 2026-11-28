//! The HDMI desktop: labwc with the device's look, and the apps that come
//! with it. `docs/desktop.md` is its guide.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]

pub mod look;
pub mod menu;
pub mod session;
