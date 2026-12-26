use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_windows_rc_exe() -> Option<PathBuf> {
    if let Ok(output) = Command::new("where.exe").arg("rc.exe").output() {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if let Some(first) = stdout.lines().next() {
                let p = PathBuf::from(first.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    let kits_root = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = fs::read_dir(&kits_root) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        versions.reverse();
        for ver_dir in versions {
            let candidate = ver_dir.join("x64").join("rc.exe");
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=assets/banana.ico");
    println!("cargo:rerun-if-changed=assets/banana.rc");

    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }

    let rc_file = Path::new("assets/banana.rc");
    let ico_file = Path::new("assets/banana.ico");
    if !rc_file.exists() || !ico_file.exists() {
        return;
    }

    let Some(rc_exe) = find_windows_rc_exe() else {
        println!("cargo:warning=Windows SDK rc.exe not found; skipping PE icon resource.");
        return;
    };

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let res_out = out_dir.join("banana.res");

    let status = Command::new(rc_exe)
        .args([
            "/nologo",
            "/fo",
            res_out.to_str().unwrap(),
            rc_file.to_str().unwrap(),
        ])
        .status()
        .expect("Failed to execute Windows SDK rc.exe");

    assert!(status.success(), "rc.exe failed compiling assets/banana.rc");
    println!("cargo:rustc-link-arg-bins={}", res_out.display());
}
