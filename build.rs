//! Cargo build script: compile the Goose-language module + runtime shim to C
//! objects and link them into the kernel.
//!
//! `src/goose/dock.goose` (Goose language, aardappel/goose) -> generated C
//! `gen/dock.c` -> `dock.o`, plus `src/goose_shim.c` -> `goose_shim.o`.
//! If a `goose` compiler binary is on PATH (or `GOOSE_BIN`), `gen/dock.c` is
//! regenerated first; otherwise the checked-in generated C is used.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn clang() -> String { env::var("CLANG").unwrap_or_else(|_| "clang".to_string()) }

fn clang_resource_dir() -> Option<String> {
    let out = Command::new(clang()).arg("-print-resource-dir").output().ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string() + "/include")
    } else { None }
}

fn compile_c(src: &Path, obj: &Path, shim: &Path, clang_inc: Option<&str>) {
    let mut cmd = Command::new(clang());
    cmd.arg("--target=i686-unknown-none-elf")
        .arg("-ffreestanding")
        .arg("-nostdlib")
        .arg("-nostdinc")
        .arg("-O1")
        .arg("-mno-sse").arg("-mno-sse2").arg("-mno-mmx").arg("-mno-80387").arg("-msoft-float").arg("-fno-math-errno")
        .arg("-c").arg(src)
        .arg("-o").arg(obj);
    if let Some(inc) = clang_inc { cmd.arg("-isystem").arg(inc); }
    cmd.arg("-isystem").arg(shim);
    let status = cmd.status().expect("failed to run clang");
    if !status.success() { panic!("clang failed on {:?}", src); }
}

fn main() {
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let root = PathBuf::from(root);
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let shim = root.join("goose-shim");

    println!("cargo::rerun-if-changed=src/goose/dock.goose");
    println!("cargo::rerun-if-changed=gen/dock.c");
    println!("cargo::rerun-if-changed=src/goose_shim.c");

    // Regenerate gen/dock.c from Goose if a compiler is available.
    let goose_src = root.join("src/goose/dock.goose");
    let gen_c = root.join("gen/dock.c");
    let goose_bin = env::var("GOOSE_BIN").ok()
        .or_else(|| which("goose"));
    if let Some(gb) = goose_bin {
        let _ = std::fs::create_dir_all(root.join("gen"));
        let _ = Command::new(&gb)
            .arg("-o").arg(&gen_c).arg(&goose_src).arg("--header").arg(root.join("gen/dock.h"))
            .status();
    }

    let clang_inc = clang_resource_dir();
    let dock_obj = out_dir.join("dock.o");
    let shim_obj = out_dir.join("goose_shim.o");
    compile_c(&gen_c, &dock_obj, &shim, clang_inc.as_deref());
    compile_c(&root.join("src/goose_shim.c"), &shim_obj, &shim, clang_inc.as_deref());

    println!("cargo::rustc-link-arg={}", dock_obj.display());
    println!("cargo::rustc-link-arg={}", shim_obj.display());
}

fn which(name: &str) -> Option<String> {
    let path = env::var_os("PATH")?;
    for dir in env::split_paths(&path) {
        let p = dir.join(name);
        if p.is_file() { return Some(p.to_string_lossy().into_owned()); }
    }
    None
}
