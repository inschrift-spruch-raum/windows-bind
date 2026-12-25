//! Memory-safe wrappers around all 13 `bindfltapi.dll` imports.
//!
//! These are *safe raw* wrappers: they use Windows-native string, handle, Boolean, and result
//! types and keep pointer construction inside this module. They do not turn the APIs into
//! platform-independent Rust operations, and the undocumented `Bf*` exports remain subject to
//! Windows-version and ABI limitations described in the workspace documentation.

use std::{
    ffi::c_void,
    mem::size_of,
    os::windows::io::AsRawHandle,
    ptr::{self, NonNull},
    slice,
    vec::Vec,
};

pub use std::os::windows::io::BorrowedHandle;
use windows_bind_sys::{
    BfAttachFilter, BfConfigureFilter, BfGenerateBatchedConfig, BfGetMappings, BfRemoveMapping,
    BfRemoveMappingEx, BfSetupFilter, BfSetupFilterEx, BfTrackWritesFromSilo, CreateBindLink,
    RemoveBindLink,
};
#[cfg(not(target_arch = "x86"))]
use windows_bind_sys::{BfGenerateMappingConfiguration, BfSetupFilterBatched};
pub use windows_core::HSTRING;
pub use windows_result::{BOOL, Error, HRESULT, Result};
pub use windows_strings::PCWSTR;

pub use windows_bind_sys::Windows::Win32::{LONG, ULONG, USHORT};
pub use windows_bind_sys::{
    BINDFLT_GET_MAPPINGS_FLAG_VOLUME, BINDFLT_GET_MAPPINGS_FLAGS, BINDFLT_SETUP_FILTER_FLAGS,
    CREATE_BIND_LINK_FLAGS,
};

const E_INVALIDARG: HRESULT = HRESULT(0x8007_0057_u32 as i32);
const E_OUTOFMEMORY: HRESULT = HRESULT(0x8007_000E_u32 as i32);
#[cfg(not(target_arch = "x86"))]
const E_UNEXPECTED: HRESULT = HRESULT(0x8000_FFFF_u32 as i32);
#[cfg(target_arch = "x86")]
const E_NOTIMPL: HRESULT = HRESULT(0x8000_4001_u32 as i32);
const ERROR_INSUFFICIENT_BUFFER: HRESULT = HRESULT(0x8007_007A_u32 as i32);
const MAPPINGS_BUFFER_BYTES: usize = 256 * 1024;
const MAPPINGS_BUFFER_WORDS: usize = MAPPINGS_BUFFER_BYTES / size_of::<u64>();
#[cfg(not(target_arch = "x86"))]
const MAPPING_CONFIGURATION_MAX_BYTES: usize = 256 * 1024;

#[cfg(not(target_arch = "x86"))]
windows_link::link!("api-ms-win-crt-private-l1-1-0.dll" "C" fn _o_free(ptr: *mut c_void));

fn error(code: HRESULT) -> Error {
    Error::from_hresult(code)
}

fn checked_u32(value: usize) -> Result<ULONG> {
    ULONG::try_from(value).map_err(|_| error(E_INVALIDARG))
}

fn validate_string(value: &HSTRING) -> Result<()> {
    if value.contains(&0) {
        Err(error(E_INVALIDARG))
    } else {
        Ok(())
    }
}

fn validate_strings(values: &[HSTRING]) -> Result<()> {
    for value in values {
        validate_string(value)?;
    }
    Ok(())
}

fn wide(value: &HSTRING) -> PCWSTR {
    PCWSTR::from_raw(value.as_ptr())
}

fn wide_array(values: &[HSTRING]) -> Vec<PCWSTR> {
    values.iter().map(wide).collect()
}

fn wide_array_ptr(values: &[PCWSTR]) -> *const *const u16 {
    if values.is_empty() {
        ptr::null()
    } else {
        values.as_ptr().cast()
    }
}

fn job_handle(job: Option<BorrowedHandle<'_>>) -> *mut c_void {
    job.map_or(ptr::null_mut(), |handle| handle.as_raw_handle())
}

/// Creates a system-wide bind link using Windows-owned UTF-16 strings.
///
/// Every string must not contain an interior NUL. `flags` is the generated Windows Bind Link
/// flag type; unsupported combinations are reported by Windows as an HRESULT failure.
pub fn create_bind_link(
    virtual_path: &HSTRING, backing_path: &HSTRING, flags: CREATE_BIND_LINK_FLAGS,
    exception_paths: &[HSTRING],
) -> Result<()> {
    validate_string(virtual_path)?;
    validate_string(backing_path)?;
    validate_strings(exception_paths)?;
    let count = checked_u32(exception_paths.len())?;
    let exceptions = wide_array(exception_paths);
    let status = unsafe {
        CreateBindLink(
            wide(virtual_path).as_ptr(),
            wide(backing_path).as_ptr(),
            flags,
            count,
            wide_array_ptr(&exceptions),
        )
    };
    HRESULT(status).ok()
}

/// Removes a bind link by its virtual path.
pub fn remove_bind_link(virtual_path: &HSTRING) -> Result<()> {
    validate_string(virtual_path)?;
    HRESULT(unsafe { RemoveBindLink(wide(virtual_path).as_ptr()) }).ok()
}

/// Requests that Bind Filter attach to a DOS path and returns its Windows `BOOL` result.
pub fn bf_attach_filter(dos_path: &HSTRING) -> Result<BOOL> {
    validate_string(dos_path)?;
    let mut attached = BOOL(0);
    let status = unsafe { BfAttachFilter(wide(dos_path).as_ptr(), &mut attached.0) };
    HRESULT(status).ok()?;
    Ok(attached)
}

/// Sends an opaque, mutable message buffer to the private `BfConfigureFilter` export.
///
/// The message format is undocumented. The function only guarantees that the FFI buffer is
/// initialized, uniquely borrowed for mutation, and no larger than the native `ULONG` length.
pub fn bf_configure_filter(message: &mut [u8]) -> Result<()> {
    if message.is_empty() {
        return Err(error(E_INVALIDARG));
    }
    let size = checked_u32(message.len())?;
    HRESULT(unsafe { BfConfigureFilter(message.as_mut_ptr().cast(), size) }).ok()
}

/// An owned batch configuration produced by [`bf_generate_batched_config`].
#[derive(Debug)]
pub struct BatchedConfig {
    bytes: Vec<u8>,
}

impl BatchedConfig {
    /// Returns the generated configuration bytes without exposing a mutable native pointer.
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Returns the number of generated bytes.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Returns whether the generated configuration is empty.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

/// Generates an owned batch configuration into an initialized output allocation.
///
/// `output_capacity` is the caller-selected maximum size as a Windows `ULONG`. If it is too small, the native HRESULT
/// is returned; the wrapper never exposes uninitialized or out-of-bounds bytes.
pub fn bf_generate_batched_config(
    config: &HSTRING, output_capacity: ULONG,
) -> Result<BatchedConfig> {
    validate_string(config)?;
    if output_capacity == 0 {
        return Err(error(E_INVALIDARG));
    }
    let config_bytes = config
        .len()
        .checked_mul(size_of::<u16>())
        .ok_or_else(|| error(E_INVALIDARG))?;
    let config_bytes = checked_u32(config_bytes)?;
    let capacity = output_capacity;
    let output_capacity = capacity as usize;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(output_capacity)
        .map_err(|_| error(E_OUTOFMEMORY))?;
    bytes.resize(output_capacity, 0);
    let mut actual_size = capacity;
    let output = if bytes.is_empty() {
        ptr::null_mut()
    } else {
        bytes.as_mut_ptr().cast()
    };
    HRESULT(unsafe {
        BfGenerateBatchedConfig(
            wide(config).as_ptr(),
            config_bytes,
            output,
            &mut actual_size,
        )
    })
    .ok()?;
    if actual_size > capacity {
        return Err(error(ERROR_INSUFFICIENT_BUFFER));
    }
    bytes.truncate(actual_size as usize);
    Ok(BatchedConfig { bytes })
}

/// Creates a mapping from the given root and target paths.
pub fn bf_setup_filter(
    job: Option<BorrowedHandle<'_>>, flags: BINDFLT_SETUP_FILTER_FLAGS, root: &HSTRING,
    target: &HSTRING, exception_paths: &[HSTRING],
) -> Result<()> {
    validate_string(root)?;
    validate_string(target)?;
    validate_strings(exception_paths)?;
    let count = checked_u32(exception_paths.len())?;
    let exceptions = wide_array(exception_paths);
    HRESULT(unsafe {
        BfSetupFilter(
            job_handle(job),
            flags,
            wide(root).as_ptr(),
            wide(target).as_ptr(),
            wide_array_ptr(&exceptions),
            count,
        )
    })
    .ok()
}

/// Removes a mapping from the given job scope, or the global scope when `job` is `None`.
pub fn bf_remove_mapping(job: Option<BorrowedHandle<'_>>, root: &HSTRING) -> Result<()> {
    validate_string(root)?;
    HRESULT(unsafe { BfRemoveMapping(job_handle(job), wide(root).as_ptr()) }).ok()
}

/// Creates a mapping with the extended export's null-SID call pattern.
///
/// This wrapper intentionally does not accept a SID pointer. The non-null SID contract has not
/// been established, so safe callers can only request the null-SID behavior.
pub fn bf_setup_filter_ex(
    job: Option<BorrowedHandle<'_>>, flags: BINDFLT_SETUP_FILTER_FLAGS, root: &HSTRING,
    target: &HSTRING, exception_paths: &[HSTRING],
) -> Result<()> {
    validate_string(root)?;
    validate_string(target)?;
    validate_strings(exception_paths)?;
    let count = checked_u32(exception_paths.len())?;
    let exceptions = wide_array(exception_paths);
    HRESULT(unsafe {
        BfSetupFilterEx(
            flags,
            job_handle(job),
            ptr::null_mut(),
            wide(root).as_ptr(),
            wide(target).as_ptr(),
            wide_array_ptr(&exceptions),
            count,
        )
    })
    .ok()
}

/// Removes a mapping through the extended export's null-SID call pattern.
pub fn bf_remove_mapping_ex(job: Option<BorrowedHandle<'_>>, root: &HSTRING) -> Result<()> {
    validate_string(root)?;
    HRESULT(unsafe { BfRemoveMappingEx(job_handle(job), ptr::null_mut(), wide(root).as_ptr()) })
        .ok()
}

/// An 8-byte-aligned, owned response buffer for `BfGetMappings`.
#[derive(Debug)]
pub struct MappingsBuffer {
    words: Vec<u64>,
    len: usize,
}

impl MappingsBuffer {
    /// Returns the valid response bytes. Parsing the private response layout is left to callers.
    pub fn as_bytes(&self) -> &[u8] {
        unsafe { slice::from_raw_parts(self.words.as_ptr().cast(), self.len) }
    }

    /// Returns the response size reported by the native function.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns whether the response has no bytes.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Queries the observed volume mode with null job and SID and a 256 KiB aligned buffer.
///
/// The returned bytes are owned. This wrapper does not interpret undocumented response contents.
pub fn bf_get_mappings(volume_path: &HSTRING) -> Result<MappingsBuffer> {
    validate_string(volume_path)?;
    let mut words = Vec::new();
    words
        .try_reserve_exact(MAPPINGS_BUFFER_WORDS)
        .map_err(|_| error(E_OUTOFMEMORY))?;
    words.resize(MAPPINGS_BUFFER_WORDS, 0);
    let mut size = MAPPINGS_BUFFER_BYTES as ULONG;
    HRESULT(unsafe {
        BfGetMappings(
            BINDFLT_GET_MAPPINGS_FLAG_VOLUME,
            ptr::null_mut(),
            wide(volume_path).as_ptr(),
            ptr::null_mut(),
            &mut size,
            words.as_mut_ptr().cast(),
        )
    })
    .ok()?;
    if size as usize > MAPPINGS_BUFFER_BYTES {
        return Err(error(ERROR_INSUFFICIENT_BUFFER));
    }
    Ok(MappingsBuffer {
        words,
        len: size as usize,
    })
}

/// Configures a filter mapping from a uniquely borrowed [`BatchedConfig`].
///
/// The batch SID slot is deliberately null. On 32-bit x86 the inspected DLL is unavailable and
/// the native ABI has not been runtime-verified, so this wrapper returns `E_NOTIMPL` there.
pub fn bf_setup_filter_batched(
    job: Option<BorrowedHandle<'_>>, flags: BINDFLT_SETUP_FILTER_FLAGS, config: &mut BatchedConfig,
    attach_paths: &[HSTRING],
) -> Result<()> {
    if config.bytes.is_empty() {
        return Err(error(E_INVALIDARG));
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (job, flags, config, attach_paths);
        return Err(error(E_NOTIMPL));
    }
    #[cfg(not(target_arch = "x86"))]
    {
        validate_strings(attach_paths)?;
        let count = checked_u32(attach_paths.len())?;
        let config_size = checked_u32(config.bytes.len())?;
        let paths = wide_array(attach_paths);
        HRESULT(unsafe {
            BfSetupFilterBatched(
                job_handle(job),
                ptr::null_mut(),
                config.bytes.as_mut_ptr().cast(),
                config_size,
                flags,
                count,
                wide_array_ptr(&paths),
            )
        })
        .ok()
    }
}

/// Generates a native mapping configuration from a private Bind Filter prototype.
///
/// `arg2` and `arg3` are retained as signed Windows `LONG` values because their meanings are
/// unknown. On x86 this wrapper returns `E_NOTIMPL`: the matching allocator provenance for the
/// private output has not been established for that architecture.
pub fn bf_generate_mapping_configuration(
    flags: ULONG, arg2: LONG, arg3: LONG, root: &HSTRING, target: &HSTRING,
    exception_paths: &[HSTRING],
) -> Result<MappingConfiguration> {
    #[cfg(target_arch = "x86")]
    {
        let _ = (flags, arg2, arg3, root, target, exception_paths);
        return Err(error(E_NOTIMPL));
    }
    #[cfg(not(target_arch = "x86"))]
    {
        validate_string(root)?;
        validate_string(target)?;
        validate_strings(exception_paths)?;
        let count = checked_u32(exception_paths.len())?;
        let exceptions = wide_array(exception_paths);
        let mut size: ULONG = 0;
        let mut buffer = ptr::null_mut();
        let status = HRESULT(unsafe {
            BfGenerateMappingConfiguration(
                flags,
                arg2,
                arg3,
                wide(root).as_ptr(),
                wide(target).as_ptr(),
                wide_array_ptr(&exceptions),
                count,
                &mut size,
                &mut buffer,
            )
        });
        if let Err(failure) = status.ok() {
            if !buffer.is_null() {
                unsafe { _o_free(buffer) };
            }
            return Err(failure);
        }
        if size as usize > MAPPING_CONFIGURATION_MAX_BYTES {
            if !buffer.is_null() {
                unsafe { _o_free(buffer) };
            }
            return Err(error(ERROR_INSUFFICIENT_BUFFER));
        }
        if size != 0 && buffer.is_null() {
            return Err(error(E_UNEXPECTED));
        }
        Ok(MappingConfiguration {
            buffer: NonNull::new(buffer.cast()),
            len: size as usize,
        })
    }
}

/// Owns the DLL-allocated bytes returned by `BfGenerateMappingConfiguration`.
#[derive(Debug)]
pub struct MappingConfiguration {
    buffer: Option<NonNull<u8>>,
    len: usize,
}

impl MappingConfiguration {
    /// Returns the configuration bytes while this owner is alive.
    pub fn as_bytes(&self) -> &[u8] {
        match self.buffer {
            Some(buffer) => unsafe { slice::from_raw_parts(buffer.as_ptr(), self.len) },
            None => &[],
        }
    }

    /// Returns the native output size in bytes.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns whether the native output contains no bytes.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[cfg(not(target_arch = "x86"))]
impl Drop for MappingConfiguration {
    fn drop(&mut self) {
        if let Some(buffer) = self.buffer {
            unsafe { _o_free(buffer.as_ptr().cast()) };
        }
    }
}

/// A typed descriptor used by the reverse-engineered `BfTrackWritesFromSilo` call.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrackWritesPathDescriptor {
    offset: ULONG,
    length_bytes: USHORT,
}

impl TrackWritesPathDescriptor {
    /// Creates a descriptor from a byte offset and a UTF-16 byte length.
    pub const fn new(offset: ULONG, length_bytes: USHORT) -> Self {
        Self {
            offset,
            length_bytes,
        }
    }
}

/// Calls the private write-tracking export with a typed, call-scoped path descriptor.
///
/// The second native slot is always zero. The descriptor's storage remains alive for the entire
/// call; the exact private semantics and supported versions are not documented by Microsoft.
pub fn bf_track_writes_from_silo(
    path: &HSTRING, job: BorrowedHandle<'_>, descriptor: TrackWritesPathDescriptor,
) -> Result<()> {
    validate_string(path)?;
    let native = windows_bind_sys::BIND_FLT_PATH_DESCRIPTOR {
        Offset: descriptor.offset,
        LengthBytes: descriptor.length_bytes,
    };
    let descriptor_ptr = (&native as *const windows_bind_sys::BIND_FLT_PATH_DESCRIPTOR) as usize;
    HRESULT(unsafe {
        BfTrackWritesFromSilo(wide(path).as_ptr(), 0, job.as_raw_handle(), descriptor_ptr)
    })
    .ok()
}
