//! Standard Rust flags, scopes, errors, and owners for safe Bind calls.
// Moved from the `safe` module to the crate root to keep public names at `windows_bind::...`.

use std::os::windows::io::{AsHandle, BorrowedHandle};
use std::{
    fmt,
    ops::{BitOr, BitOrAssign},
};

use crate::raw;

/// Result returned by the Safe Rust Bind interface.
pub type Result<T> = std::result::Result<T, BindError>;

/// A failed Bind call, preserving its HRESULT as a plain signed integer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BindError {
    hresult: i32,
}

impl BindError {
    /// Returns the original HRESULT bit pattern as a signed 32-bit value.
    pub const fn hresult(self) -> i32 {
        self.hresult
    }
}

impl From<raw::Error> for BindError {
    fn from(error: raw::Error) -> Self {
        Self {
            hresult: error.code().0,
        }
    }
}

impl fmt::Display for BindError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Bind call failed with HRESULT 0x{:08X}",
            self.hresult as u32
        )
    }
}

impl std::error::Error for BindError {}

/// Flags accepted by `CreateBindLink`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BindLinkFlags(u32);

impl BindLinkFlags {
    /// No Bind Link flags.
    pub const NONE: Self = Self(0);
    /// Restricts writes made through the virtual path.
    pub const READ_ONLY: Self = Self(0x0000_0001);
    /// Requests a merged directory view.
    pub const MERGED: Self = Self(0x0000_0002);

    /// Creates flags from their raw bit pattern.
    ///
    /// Windows validates whether a combination is meaningful for the selected API.
    pub const fn from_bits_retain(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw bit pattern.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns whether all bits in `other` are present.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for BindLinkFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for BindLinkFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Flags accepted by the undocumented Bind Filter mapping exports.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FilterFlags(u32);

impl FilterFlags {
    /// No Bind Filter flags.
    pub const NONE: Self = Self(0);
    /// Requests read-only access through the virtual path.
    pub const READ_ONLY_MAPPING: Self = Self(0x0000_0001);
    /// Requests merged directory behavior.
    pub const MERGED_BIND_MAPPING: Self = Self(0x0000_0002);
    /// Uses the current silo mapping for a silo job.
    pub const USE_CURRENT_SILO_MAPPING: Self = Self(0x0000_0004);
    /// `REPARSE_ON_FILES`, whose complete semantics are undocumented.
    pub const REPARSE_ON_FILES: Self = Self(0x0000_0008);
    /// `SKIP_SHARING_CHECK`, whose availability depends on the native implementation.
    pub const SKIP_SHARING_CHECK: Self = Self(0x0000_0010);
    /// `CLOUD_FILES_ECPS`; this name does not guarantee Cloud Files behavior.
    pub const CLOUD_FILES_ECPS: Self = Self(0x0000_0020);
    /// Requests that multiple targets are not used for one virtual root.
    pub const NO_MULTIPLE_TARGETS: Self = Self(0x0000_0040);
    /// `IMMUTABLE_BACKING`; this is not a filesystem permission guarantee.
    pub const IMMUTABLE_BACKING: Self = Self(0x0000_0080);
    /// `PREVENT_CASE_SENSITIVE_BINDING`, whose full behavior is undocumented.
    pub const PREVENT_CASE_SENSITIVE_BINDING: Self = Self(0x0000_0100);
    /// `EMPTY_VIRT_ROOT`, whose full behavior is undocumented.
    pub const EMPTY_VIRT_ROOT: Self = Self(0x0000_0200);
    /// `NO_REPARSE_ON_ROOT`, whose full behavior is undocumented.
    pub const NO_REPARSE_ON_ROOT: Self = Self(0x1000_0000);
    /// `BATCHED_REMOVE_MAPPINGS`, whose full behavior is undocumented.
    pub const BATCHED_REMOVE_MAPPINGS: Self = Self(0x2000_0000);

    /// Creates flags from their raw bit pattern.
    ///
    /// The names and semantics of several bits are not a stable Windows contract.
    pub const fn from_bits_retain(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw bit pattern.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns whether all bits in `other` are present.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for FilterFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for FilterFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Global or job-scoped operation selection without exposing a raw Windows handle.
#[derive(Clone, Copy, Debug)]
pub struct MappingScope<'a> {
    job: Option<BorrowedHandle<'a>>,
}

impl MappingScope<'static> {
    /// Selects the system-wide mapping scope represented by a null job handle.
    pub const fn global() -> Self {
        Self { job: None }
    }
}

impl<'a> MappingScope<'a> {
    /// Selects a job scope while borrowing its handle for each synchronous call.
    pub fn for_job<H: AsHandle + ?Sized>(job: &'a H) -> Self {
        Self {
            job: Some(job.as_handle()),
        }
    }

    pub(super) fn borrowed_job(self) -> Option<BorrowedHandle<'a>> {
        self.job
    }
}

/// An owned batch configuration generated by [`crate::bf_generate_batched_config`].
#[derive(Debug)]
pub struct BatchedConfig {
    pub(super) inner: raw::BatchedConfig,
}

impl BatchedConfig {
    /// Returns the generated bytes.
    pub fn as_bytes(&self) -> &[u8] {
        self.inner.as_bytes()
    }

    /// Returns the number of generated bytes.
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns whether the configuration has no bytes.
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

/// The two signed arguments observed in a private mapping-configuration prototype.
///
/// Their meaning is unknown and they are passed through unchanged as 32-bit values.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PrivateMappingConfigurationArgs {
    arg2: i32,
    arg3: i32,
}

impl PrivateMappingConfigurationArgs {
    /// Stores the two opaque signed values.
    pub const fn new(arg2: i32, arg3: i32) -> Self {
        Self { arg2, arg3 }
    }

    /// Returns the first opaque value.
    pub const fn first(self) -> i32 {
        self.arg2
    }

    /// Returns the second opaque value.
    pub const fn second(self) -> i32 {
        self.arg3
    }
}

/// A Rust description of the observed private write-tracking descriptor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WriteTrackingDescriptor {
    offset: u32,
    length_bytes: u16,
}

impl WriteTrackingDescriptor {
    /// Creates a descriptor from an offset and a byte length.
    pub const fn new(offset: u32, length_bytes: u16) -> Self {
        Self {
            offset,
            length_bytes,
        }
    }

    /// Returns the byte offset.
    pub const fn offset(self) -> u32 {
        self.offset
    }

    /// Returns the byte length.
    pub const fn length_bytes(self) -> u16 {
        self.length_bytes
    }
}
