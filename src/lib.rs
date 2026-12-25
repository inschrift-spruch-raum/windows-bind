//! Safe raw wrappers for the Windows Bind Link and Bind Filter exports.
//!
//! The [`raw`] module uses Windows-native strings, handles, and HRESULTs. Safe Rust functions and
//! types are exported from this crate's root and accept standard paths and values.

#[cfg(windows)]
pub mod raw;

#[cfg(windows)]
mod func;
#[cfg(windows)]
mod types;

#[cfg(windows)]
pub use func::*;
#[cfg(windows)]
pub use types::*;
