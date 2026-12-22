#![no_std]
#![allow(non_snake_case)]
#![allow(non_camel_case_types)]

//! Raw bindings for the Windows Bind Link and Bind Filter APIs.
//!
//! Generated from the hand-maintained RDL in `metadata/bind.rdl` by the official
//! Microsoft `windows-rdl` and `windows-bindgen` crates.
//!
//! Every imported function is unsafe. See the package README before using
//! `BfConfigureFilter`, `BfGenerateMappingConfiguration`, or `BfTrackWritesFromSilo`;
//! their prototypes are incomplete or reverse-engineered.

include!(concat!(env!("OUT_DIR"), "/bindings.rs"));

pub use Windows::Win32::Storage::FileSystem::*;

// windows-bindgen relocates foundational Win32 types such as GUID to the generated root.
const _: [(); 16] = [(); core::mem::size_of::<GUID>()];
const _: [(); 8] = [(); core::mem::size_of::<BINDFLT_GET_MAPPINGS_TARGET_ENTRY>()];
const _: [(); 20] = [(); core::mem::size_of::<BINDFLT_GET_MAPPINGS_ENTRY>()];
const _: [(); 12] = [(); core::mem::size_of::<BINDFLT_GET_MAPPINGS_INFO>()];
const _: [(); 8] = [(); core::mem::size_of::<BIND_FLT_PATH_DESCRIPTOR>()];
const _: [(); 1] = [(); core::mem::size_of::<VETO_BINDING_ECP_CONTEXT>()];
