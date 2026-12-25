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
and these functions must not be treated as supported Windows APIs. For the inspected build,
`BfTrackWritesFromSilo` takes a path in its first slot, leaves the second slot unused, and forwards
a job handle and pointer-sized packed descriptor to its private request. This observation is not a
stable public contract.

The `windows-bind-sys` crate remains the direct unsafe ABI layer. The root `windows-bind` crate provides a `raw` module using Windows types such as `HSTRING`, borrowed `HANDLE`, `BOOL`, HRESULT-backed `Result`, flags, and native RAII owners. Its Safe Rust wrappers are exported directly from the `windows_bind` crate root and use standard `Path`, `str`, `bool`, `Vec<u8>`, Rust flags, and a borrowed job scope. Both interfaces cover all 13 imports. Extended SID operations are restricted to null-SID call patterns, mapping queries are restricted to the observed VOLUME mode and an aligned output buffer capped at 256 KiB, and batch setup accepts only a value produced by the batch generator. These are constrained Rust interfaces, not a claim that private prototypes are documented or stable.

IDA analysis of the inspected x64 `bindfltapi.dll` shows `BfGenerateMappingConfiguration` returns a buffer built with the DLL's imported UCRT `malloc`, while the same DLL imports the paired `api-ms-win-crt-private-l1-1-0!_o_free`. The raw wrapper owns this allocation in `MappingConfiguration` and calls that matching API-set deallocator in `Drop`; the Safe Rust wrapper copies the bounded bytes into a standard `Vec<u8>`. It does not guess `LocalFree`, `HeapFree`, or `Vec::from_raw_parts`. An i686 link probe imports `_o_free`, matching the local SysWOW64 UCRT export, but the x86 Bind DLL is absent, so its allocator provenance remains unverified. The direct sys declarations remain unsafe for callers that need the raw ABI outside the root wrapper's constrained interface.

The WDK `VETO_BINDING_ECP_CONTEXT` and `GUID_ECP_TYPE_VETO_BINDING` are included as metadata
types for minifilter integration. They are not imports from `bindfltapi.dll` and do not create a
user-mode call into the kernel filter.
