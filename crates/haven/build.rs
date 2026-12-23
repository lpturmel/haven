//! Compile Haven's presentation layer alongside Hemlock's independent runtime.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-env-changed=BLOOD");
    let compiler = env::var_os("BLOOD").map(PathBuf::from).unwrap_or_else(|| {
        let local = PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".blood/bin/blood");
        if local.is_file() {
            local
        } else {
            "blood".into()
        }
    });
    if compiler.is_absolute() {
        println!("cargo:rerun-if-changed={}", compiler.display());
    }
    assert_eq!(
        env::var("HOST").unwrap(),
        env::var("TARGET").unwrap(),
        "Haven builds for the host architecture"
    );
    // Keep compiler state private to the target and profile. Removing a source
    // file must remove it from the compiler's input on incremental builds too.
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let package = out.join("ui");
    fs::create_dir_all(&package).unwrap();
    for file in fs::read_dir(&package).unwrap() {
        let file = file.unwrap();
        if file.path().extension().is_some_and(|e| e == "blood")
            && !PathBuf::from("ui").join(file.file_name()).exists()
        {
            fs::remove_file(file.path()).unwrap();
        }
    }
    for file in fs::read_dir("ui").unwrap() {
        let file = file.unwrap();
        if file.path().is_file() && file.path().extension().is_some_and(|e| e == "blood") {
            fs::copy(file.path(), package.join(file.file_name())).unwrap();
        }
    }
    let status = Command::new(compiler)
        .current_dir(&package)
        .args([
            "build",
            "haven_views",
            "--release",
            "--emit",
            "staticlib",
            "--rt-prefix",
            "haven_ui",
            "--emit-header",
            "../haven_views.h",
            "-o",
            "../libhaven_views.a",
        ])
        .status()
        .expect("install Blood 0.0.19 or set BLOOD to the compiler's absolute path");
    assert!(status.success(), "failed to build the Haven UI");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=haven_views");
}
