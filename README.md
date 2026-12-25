# windows-bind

Safe Rust and safe raw wrappers for the Windows Bind Link and Bind Filter APIs.

The workspace contains two crates:

- `windows-bind-sys` is the generated, direct unsafe ABI layer for all 13 `bindfltapi.dll` exports.
- `windows-bind` provides both `raw` (Windows-native types) and `safe` (ordinary Rust types) interfaces.

## Safe raw layer

On Windows, [`windows_bind::raw`] wraps all 13 imports:

- `CreateBindLink` and `RemoveBindLink` use `HSTRING`, `PCWSTR`, generated flags, and `windows_result::Result`.
- filter setup/removal accepts borrowed `BorrowedHandle` values, so the wrapper never takes ownership of a caller's job handle.
- `BfAttachFilter` returns the Windows `BOOL` result.
- opaque configuration and mapping outputs are owned buffers with Rust `Drop` semantics; the mapping-configuration owner calls the matching UCRT `_o_free` import recorded by the inspected DLL, and its safe view is capped at 256 KiB.
- extended SID entry points deliberately expose only the null-SID call pattern; the undocumented non-null SID contract is not guessed.
- mapping queries deliberately expose the observed VOLUME/null-job/null-SID mode and an owned, aligned response buffer.
- `BfTrackWritesFromSilo` uses a typed descriptor whose storage remains alive across the call.

These wrappers use Windows-native types and protect Rust memory ownership and pointer construction. They do not claim that undocumented Bind Filter prototypes are stable or supported by Microsoft. All 13 imports remain static imports from `bindfltapi.dll`, so a target missing any selected export can fail during DLL loading even when the caller uses only a documented entry point. Windows permissions, DLL availability, and API version behavior remain part of the caller's operating-system contract.

## Safe Rust layer

Safe Rust functions and types are exported from the crate root (`windows_bind::*`). They accept standard paths and strings, return `bool` and owned `Vec<u8>` values, and expose flags and mapping scope as Rust types. All 13 exports have wrappers, including constrained entry points for undocumented functions.

```rust,ignore
use std::path::{Path, PathBuf};
use windows_bind::{create_bind_link, BindLinkFlags};

let no_exceptions: Vec<PathBuf> = Vec::new();
create_bind_link(
    Path::new(r"C:\Virtual\Example"),
    Path::new(r"D:\Backing\Example"),
    BindLinkFlags::MERGED,
    &no_exceptions,
)?;
```

Exception and attach path parameters use `&[PathBuf]`, so an empty list is `&[]`. Job-scoped operations accept `MappingScope::for_job(&job)`; `MappingScope::global()` selects the null job handle.

Private response buffers are returned as bytes and are not decoded as stable Windows structures. The extended SID calls use only the observed null-SID pattern, mapping queries use the observed VOLUME mode, and x86 private batch/configuration calls return `E_NOTIMPL`.

The generated ABI and evidence notes are documented in [`windows-bind-sys/README.md`](windows-bind-sys/README.md) and [`docs/bind-api.md`](docs/bind-api.md).
