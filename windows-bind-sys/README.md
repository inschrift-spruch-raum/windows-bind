# windows-bind-sys

Raw Rust imports and metadata types for Windows Bind Link / Bind Filter.

The declarations live in [`metadata/bind.rdl`](metadata/bind.rdl). The build script runs
Microsoft’s `windows-rdl` Reader to compile that file to WinMD, then runs `windows-bindgen` in
raw `.sys()` mode. The generated module and function imports are re-exported from the crate root.

Types already defined by the `windows-rs` default WinMD are referenced with their full
`Windows::Win32::...` paths. The RDL does not redeclare aliases such as `PCWSTR`, `HANDLE`,
`HRESULT`, `GUID`, or `ULONG`; pointer and count fields use the Windows metadata aliases where
their native meaning is established. `usize` remains only for the two parameters whose meaning
could not be recovered from the reverse-engineered `BfTrackWritesFromSilo` prototype; enum
backing types use RDL’s required primitive representation.

```rust
use windows_bind_sys::{CreateBindLink, CREATE_BIND_LINK_FLAG_MERGED};
```

These are unsafe imports. The crate statically declares imports from `bindfltapi.dll`; generated
bindings do not check whether the DLL or a particular export is available on the target Windows
version. No runtime fallback or `LoadLibrary` probing is performed.

## Evidence and limitations

`CreateBindLink` and `RemoveBindLink` are the documented Win32 APIs. `BfSetupFilter`,
`BfRemoveMapping`, and `BfGetMappings` have first-party call sites in Microsoft projects. Five
additional `Bf*` declarations follow the third-party reverse-engineered header checked against the
export/import evidence recorded in [`docs/bind-api.md`](../docs/bind-api.md). They are undocumented
and their parameter contracts are not promised by Microsoft.

IDA analysis of the current x64 `bindfltapi.dll` recovers the `BfConfigureFilter` message buffer
and size positions, and recovers the root path, target path, exception array/count, output size,
and output pointer positions for `BfGenerateMappingConfiguration`. The private message/configuration
semantics remain undocumented: `BfGenerateMappingConfiguration` keeps two integer arguments opaque,
and these functions must not be called as supported APIs. `BfTrackWritesFromSilo` is also internal:
its first two slots are opaque, and its observed job-handle and path-descriptor arguments do not
amount to a supported public contract. These declarations should remain isolated from safe wrappers
until a target-specific prototype is established.

The WDK `VETO_BINDING_ECP_CONTEXT` and `GUID_ECP_TYPE_VETO_BINDING` are included as metadata
types for minifilter integration. They are not imports from `bindfltapi.dll` and do not create a
user-mode call into the kernel filter.
