//! Platform-independent configuration and validation for Vortex.
//! The native Windows shell is in `entry.rs`, `ui.rs` and `win32.rs`.

pub mod model;

#[cfg(windows)]
pub mod cef;
#[cfg(windows)]
pub mod entry;
#[cfg(windows)]
pub mod process;
#[cfg(windows)]
pub mod ui;
#[cfg(windows)]
pub mod win32;
