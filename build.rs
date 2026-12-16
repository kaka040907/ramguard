use std::env;
use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

const MSYS2_WINDRES: &str = r"C:\msys64\ucrt64\bin\windres.exe";

fn run_windres(program: &Path, manifest_dir: &Path, out_obj: &Path) -> std::io::Result<std::process::Output> {
    let mut cmd = Command::new(program);
    cmd.current_dir(manifest_dir)
        .arg("--input")
        .arg("assets/ramguard.rc")
        .arg("--output-format=coff")
        .arg("--output")
        .arg(out_obj)
        .arg("--include-dir")
        .arg("assets");

    // Ensure windres can locate its preprocessor (gcc) if invoked via an explicit path.
    if let Some(parent) = program.parent() {
        if !parent.as_os_str().is_empty() {
            let mut paths = vec![parent.to_path_buf()];
            if let Some(existing) = env::var_os("PATH") {
                paths.extend(env::split_paths(&existing));
            }
            if let Ok(joined) = env::join_paths(paths) {
                cmd.env("PATH", joined);
            }
        }
    }

    cmd.output()
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/ramguard.rc");
    println!("cargo:rerun-if-changed=assets/ramguard.ico");
    println!("cargo:rerun-if-changed=assets/ramguard.manifest");
    println!("cargo:rerun-if-env-changed=WINDRES");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        println!("cargo:warning=MSVC target detected; skipping windres resource compilation.");
        return;
    }

    let manifest_dir = match env::var_os("CARGO_MANIFEST_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => {
            println!("cargo:warning=CARGO_MANIFEST_DIR is not set; skipping Windows resources.");
            return;
        }
    };

    let out_dir = match env::var_os("OUT_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => {
            println!("cargo:warning=OUT_DIR is not set; skipping Windows resources.");
            return;
        }
    };

    let out_obj = out_dir.join("ramguard_res.o");

    let explicit_windres = env::var_os("WINDRES").filter(|v| !v.is_empty());
    let primary_prog: OsString = explicit_windres
        .clone()
        .unwrap_or_else(|| OsString::from("windres"));

    let result = match run_windres(Path::new(&primary_prog), &manifest_dir, &out_obj) {
        Err(err) if err.kind() == ErrorKind::NotFound && explicit_windres.is_none() => {
            let fallback = Path::new(MSYS2_WINDRES);
            if fallback.is_file() {
                run_windres(fallback, &manifest_dir, &out_obj)
            } else {
                Err(err)
            }
        }
        other => other,
    };

    match result {
        Ok(output) if output.status.success() => {
            println!("cargo:rustc-link-arg-bins={}", out_obj.display());
        }
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = stderr.lines().next().unwrap_or("unknown windres error");
            println!(
                "cargo:warning=windres failed ({}): {}; building without embedded icon/manifest.",
                output.status, detail
            );
        }
        Err(err) => {
            println!(
                "cargo:warning=windres not available ({}); building without embedded icon/manifest.",
                err
            );
        }
    }
}
