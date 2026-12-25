//! Memory-safe wrappers around all 13 `bindfltapi.dll` imports.
//!
//! These are *safe raw* wrappers: they use Windows-native string, handle, Boolean, and result
//! types and keep pointer construction inside this module. They do not turn the APIs into
//! platform-independent Rust operations, and the undocumented `Bf*` exports remain subject to
//! Windows-version and ABI limitations described in the workspace documentation.

mod func;
mod types;

pub use func::*;
pub use types::*;
