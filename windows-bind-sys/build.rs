use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=metadata/bind.rdl");

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let winmd = out_dir.join("windows-bind.winmd");

    windows_rdl::reader()
        .input("metadata/bind.rdl")
        .reference_default()
        .output(&winmd)
        .write()
        .expect("compile Bind API RDL to WinMD");

    windows_bindgen::builder()
        .input(&winmd)
        .input_default()
        .output(out_dir.join("bindings.rs"))
        .sys()
        .modules()
        .filter("Windows.Win32.Storage.FileSystem")
        .write();
}
