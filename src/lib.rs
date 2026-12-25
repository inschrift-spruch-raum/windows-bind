//! Safe raw wrappers for the Windows Bind Link and Bind Filter exports.
//!
//! The wrappers use Windows string, handle, and HRESULT types while keeping native pointers
//! private. Only the [`raw`] module is available on Windows targets.

#[cfg(windows)]
pub mod raw;
