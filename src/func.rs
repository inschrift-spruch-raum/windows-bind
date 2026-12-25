//! Safe Rust calls using standard paths, strings, booleans, and byte buffers.

use std::{os::windows::ffi::OsStrExt, os::windows::io::AsHandle, path::Path};

use crate::raw;
use crate::{
    BatchedConfig, BindError, BindLinkFlags, FilterFlags, MappingScope,
    PrivateMappingConfigurationArgs, Result, WriteTrackingDescriptor,
};

const E_INVALIDARG: i32 = 0x8007_0057_u32 as i32;

fn invalid_argument() -> BindError {
    BindError::from(raw::Error::from_hresult(raw::HRESULT(E_INVALIDARG)))
}

fn path_string(path: &Path) -> Result<raw::HSTRING> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        return Err(invalid_argument());
    }
    Ok(raw::HSTRING::from_wide(&wide))
}

fn path_strings(paths: &[std::path::PathBuf]) -> Result<Vec<raw::HSTRING>> {
    paths
        .iter()
        .map(|path| path_string(path.as_ref()))
        .collect()
}

fn convert<T>(result: raw::Result<T>) -> Result<T> {
    result.map_err(BindError::from)
}

/// Creates a system-wide bind link from Rust paths.
pub fn create_bind_link(
    virtual_path: impl AsRef<Path>, backing_path: impl AsRef<Path>, flags: BindLinkFlags,
    exception_paths: &[std::path::PathBuf],
) -> Result<()> {
    let virtual_path = path_string(virtual_path.as_ref())?;
    let backing_path = path_string(backing_path.as_ref())?;
    let exception_paths = path_strings(exception_paths)?;
    convert(raw::create_bind_link(
        &virtual_path,
        &backing_path,
        flags.bits() as _,
        &exception_paths,
    ))
}

/// Removes a bind link by its Rust path.
pub fn remove_bind_link(path: impl AsRef<Path>) -> Result<()> {
    let path = path_string(path.as_ref())?;
    convert(raw::remove_bind_link(&path))
}

/// Attaches Bind Filter to a DOS path and returns the native boolean result.
pub fn bf_attach_filter(path: impl AsRef<Path>) -> Result<bool> {
    let path = path_string(path.as_ref())?;
    convert(raw::bf_attach_filter(&path)).map(|attached| attached.as_bool())
}

/// Sends an opaque mutable message to the private configuration export.
///
/// The message format and compatibility contract are undocumented.
pub fn bf_configure_filter(message: &mut [u8]) -> Result<()> {
    convert(raw::bf_configure_filter(message))
}

/// Generates an owned batch configuration from a UTF-8 configuration string.
pub fn bf_generate_batched_config(config: &str, output_capacity: usize) -> Result<BatchedConfig> {
    let capacity = u32::try_from(output_capacity).map_err(|_| invalid_argument())?;
    let config = raw::HSTRING::from(config);
    convert(raw::bf_generate_batched_config(&config, capacity)).map(|inner| BatchedConfig { inner })
}

/// Creates a mapping in the selected global or job scope.
pub fn bf_setup_filter(
    scope: MappingScope<'_>, flags: FilterFlags, root: impl AsRef<Path>, target: impl AsRef<Path>,
    exceptions: &[std::path::PathBuf],
) -> Result<()> {
    let root = path_string(root.as_ref())?;
    let target = path_string(target.as_ref())?;
    let exceptions = path_strings(exceptions)?;
    convert(raw::bf_setup_filter(
        scope.borrowed_job(),
        flags.bits() as _,
        &root,
        &target,
        &exceptions,
    ))
}

/// Removes a mapping in the selected scope.
pub fn bf_remove_mapping(scope: MappingScope<'_>, root: impl AsRef<Path>) -> Result<()> {
    let root = path_string(root.as_ref())?;
    convert(raw::bf_remove_mapping(scope.borrowed_job(), &root))
}

/// Creates a mapping through the private extended export using its observed null-SID call pattern.
pub fn bf_setup_filter_ex(
    scope: MappingScope<'_>, flags: FilterFlags, root: impl AsRef<Path>, target: impl AsRef<Path>,
    exceptions: &[std::path::PathBuf],
) -> Result<()> {
    let root = path_string(root.as_ref())?;
    let target = path_string(target.as_ref())?;
    let exceptions = path_strings(exceptions)?;
    convert(raw::bf_setup_filter_ex(
        scope.borrowed_job(),
        flags.bits() as _,
        &root,
        &target,
        &exceptions,
    ))
}

/// Removes a mapping through the private extended export using its observed null-SID call pattern.
pub fn bf_remove_mapping_ex(scope: MappingScope<'_>, root: impl AsRef<Path>) -> Result<()> {
    let root = path_string(root.as_ref())?;
    convert(raw::bf_remove_mapping_ex(scope.borrowed_job(), &root))
}

/// Queries the observed VOLUME mode and returns an owned response byte vector.
///
/// The response layout is not decoded because it belongs to an undocumented interface.
pub fn bf_get_mappings(path: impl AsRef<Path>) -> Result<Vec<u8>> {
    let path = path_string(path.as_ref())?;
    convert(raw::bf_get_mappings(&path)).map(|buffer| buffer.as_bytes().to_vec())
}

/// Configures a mapping from a generated batch buffer in the selected scope.
///
/// On x86 the underlying wrapper returns `E_NOTIMPL` because the Bind DLL ABI is unavailable for verification.
pub fn bf_setup_filter_batched(
    scope: MappingScope<'_>, flags: FilterFlags, config: &mut BatchedConfig,
    attach_paths: &[std::path::PathBuf],
) -> Result<()> {
    let attach_paths = path_strings(attach_paths)?;
    convert(raw::bf_setup_filter_batched(
        scope.borrowed_job(),
        flags.bits() as _,
        &mut config.inner,
        &attach_paths,
    ))
}

/// Generates bytes using the private mapping-configuration prototype.
///
/// `args` names two signed values whose native meaning is unknown. Output is returned as bytes and not parsed.
pub fn bf_generate_mapping_configuration(
    flags: FilterFlags, args: PrivateMappingConfigurationArgs, root: impl AsRef<Path>,
    target: impl AsRef<Path>, exceptions: &[std::path::PathBuf],
) -> Result<Vec<u8>> {
    let root = path_string(root.as_ref())?;
    let target = path_string(target.as_ref())?;
    let exceptions = path_strings(exceptions)?;
    convert(raw::bf_generate_mapping_configuration(
        flags.bits(),
        args.first(),
        args.second(),
        &root,
        &target,
        &exceptions,
    ))
    .map(|buffer| buffer.as_bytes().to_vec())
}

/// Tracks writes through the private export using the observed path descriptor.
///
/// This function is synchronous and keeps the borrowed job handle and UTF-16 path alive for the call.
pub fn bf_track_writes_from_silo(
    path: impl AsRef<Path>, job: &impl AsHandle, descriptor: WriteTrackingDescriptor,
) -> Result<()> {
    let path = path_string(path.as_ref())?;
    let descriptor =
        raw::TrackWritesPathDescriptor::new(descriptor.offset(), descriptor.length_bytes());
    convert(raw::bf_track_writes_from_silo(
        &path,
        job.as_handle(),
        descriptor,
    ))
}
