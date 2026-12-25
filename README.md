# windows-bind

Safe raw wrappers for the Windows Bind Link and Bind Filter APIs.

The workspace contains two crates:

- `windows-bind-sys` is the generated, direct unsafe ABI layer for all 13 `bindfltapi.dll` exports.
- `windows-bind` is the safe raw layer. Its `raw` module uses Windows-native types from `windows-core`, `windows-strings`, and `windows-result` instead of flattening the interface into ordinary Rust strings and integers.

## Safe raw layer

On Windows, [`windows_bind::raw`] wraps all 13 imports:

- `CreateBindLink` and `RemoveBindLink` use `HSTRING`, `PCWSTR`, generated flags, and `windows_result::Result`.
- filter setup/removal accepts borrowed `BorrowedHandle` values, so the wrapper never takes ownership of a caller's job handle.
- `BfAttachFilter` returns the Windows `BOOL` result.
- opaque configuration and mapping outputs are owned buffers with Rust `Drop` semantics; the mapping-configuration owner calls the matching UCRT `_o_free` import recorded by the inspected DLL, and its safe view is capped at 256 KiB.
- extended SID entry points deliberately expose only the null-SID call pattern; the undocumented non-null SID contract is not guessed.
- mapping queries deliberately expose the observed VOLUME/null-job/null-SID mode and an owned, aligned response buffer.
- `BfTrackWritesFromSilo` uses a typed descriptor whose storage remains alive across the call.

These wrappers are safe with respect to Rust memory ownership and pointer construction, but they do not claim that undocumented Bind Filter prototypes are stable or supported by Microsoft. All 13 imports remain static imports from `bindfltapi.dll`, so a target missing any selected export can fail during DLL loading even when the caller uses only a documented entry point. Windows permissions, DLL availability, and API version behavior remain part of the caller's operating-system contract.

The generated ABI and evidence notes are documented in [`windows-bind-sys/README.md`](windows-bind-sys/README.md) and [`docs/bind-api.md`](docs/bind-api.md).
