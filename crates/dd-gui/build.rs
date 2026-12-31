//! 构建期资源：把 `assets/app.ico` 编成 PE 图标资源（RT_ICON / RT_GROUP_ICON）挂到 bin。
//!
//! 宿主内置扩展全部 in-process，无内嵌 exe 物化机制。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    embed_exe_icon(&manifest_dir, &out_dir);
}

/// Windows-gnu：把 `assets/app.ico` 编成 PE 资源（`RT_ICON` / `RT_GROUP_ICON`），
/// 否则解压出来的 exe 在资源管理器里只有系统默认的白纸图标。
///
/// 背景：宿主的图标此前只「运行期字节物化给托盘」（`tray.rs` 的
/// `include_bytes!("../assets/app.ico")`），PE 资源表里从来没有图标——资源管理器、
/// 任务栏固定项、桌面快捷方式取的都是资源表，所以显示通用图标。
/// 旧结论「windows-gnu 没有 windres」在本机与 CI 都不成立：mingw-w64 自带
/// `windres`（本机 `G:\mingw64\bin`，CI 由 `choco install mingw` 提供）。
///
/// 找不到 windres 或非 windows-gnu 目标 → 只告警跳过，不让图标成为构建的新单点。
fn embed_exe_icon(manifest_dir: &Path, out_dir: &Path) {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        println!("cargo:warning=exe 图标未嵌入：仅 windows-gnu 目标走 windres（当前非 gnu）");
        return;
    }

    let ico = manifest_dir.join("assets").join("app.ico");
    if !ico.is_file() {
        println!("cargo:warning=exe 图标未嵌入：缺少 {}", ico.display());
        return;
    }
    println!("cargo:rerun-if-changed={}", ico.display());

    let Some(windres) = find_windres() else {
        println!(
            "cargo:warning=exe 图标未嵌入：PATH 中没有 windres.exe（mingw-w64 自带，装 mingw 即可）"
        );
        return;
    };

    // 资源 ID 用 1：与 rustc 自带的 RT_MANIFEST（ID 1，类型不同）不冲突。
    let rc_path = out_dir.join("app-icon.rc");
    let obj_path = out_dir.join("app-icon.o");
    let ico_lit = ico.display().to_string().replace('\\', "/");
    if fs::write(&rc_path, format!("1 ICON \"{ico_lit}\"\n")).is_err() {
        println!("cargo:warning=exe 图标未嵌入：写 {}", rc_path.display());
        return;
    }

    let out = Command::new(&windres)
        .arg("-O")
        .arg("coff")
        .arg("-i")
        .arg(&rc_path)
        .arg("-o")
        .arg(&obj_path)
        .output();
    match out {
        Ok(o) if o.status.success() => {
            // 只挂到 bin：lib/test 不需要图标资源，也避免链接期重复。
            println!("cargo:rustc-link-arg-bins={}", obj_path.display());
        }
        Ok(o) => println!(
            "cargo:warning=exe 图标未嵌入：windres 失败（{}）{}",
            o.status,
            String::from_utf8_lossy(&o.stderr).trim()
        ),
        Err(e) => println!("cargo:warning=exe 图标未嵌入：无法执行 windres（{e}）"),
    }
}

/// 先认 `WINDRES` 环境变量，再在 `PATH` 里找 `windres.exe`。
fn find_windres() -> Option<PathBuf> {
    if let Some(p) = env::var_os("WINDRES").map(PathBuf::from) {
        if p.is_file() {
            return Some(p);
        }
    }
    env::split_paths(&env::var_os("PATH")?)
        .map(|d| d.join("windres.exe"))
        .find(|p| p.is_file())
}
